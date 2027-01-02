import { CreativeStudioEngineBridge } from "./engine-bridge.js";

(() => {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const NS = "http://www.w3.org/2000/svg";
  const stage = $("stage"), artwork = $("artwork"), selectionLayer = $("selectionLayer");
  const state = { name:"Untitled design", background:"#ffffff", objects:[], selected:null, tool:"select", zoom:1, history:[], future:[], drag:null };
  let toastTimer;
  let engine = null;
  let engineInitPromise = null;
  let engineSyncQueued = false;
  let engineSyncPromise = null;
  let uiRevision = 0;
  let engineSyncFailed = false;
  const engineIds = new Map();
  const engineState = new Map();
  let lastEngineOrder = [];
  let lastEngineSelection = null;
  const clone = (value) => JSON.parse(JSON.stringify(value));
  const uid = () => "node-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2,7);
  const safeColor = (v) => /^#[0-9a-f]{6}$/i.test(v) ? v : "#8b7cf6";
  const esc = (s) => String(s ?? "").slice(0,500);
  const svgEl = (tag, attrs={}) => { const el=document.createElementNS(NS,tag); Object.entries(attrs).forEach(([k,v])=>el.setAttribute(k,String(v))); return el; };

  const selected = () => state.objects.find(o=>o.id===state.selected) || null;
  function queueEngineSync(){
    if(engineSyncQueued || engineSyncFailed || state.drag) return;
    engineSyncQueued=true;
    requestAnimationFrame(async()=>{
      engineSyncQueued=false;
      try { await syncEngine(); }
      catch(error){ engineSyncFailed=true; console.error("Creative Studio engine sync failed",error); toast("Engine connection failed. Build the WASM package and reload."); }
    });
  }
  function syncEngine(){
    if(engineSyncPromise) return engineSyncPromise;
    const revisionAtStart=uiRevision;
    engineSyncPromise=syncEngineNow().finally(()=>{
      engineSyncPromise=null;
      if(uiRevision!==revisionAtStart) queueEngineSync();
    });
    return engineSyncPromise;
  }
  async function syncEngineNow(){
    if(!engine){ if(!engineInitPromise) engineInitPromise=CreativeStudioEngineBridge.create(1200,800); engine=await engineInitPromise; }
    const currentIds=new Set(state.objects.map(o=>o.id));
    for(const [localId,runtimeId] of [...engineIds]){
      if(!currentIds.has(localId)){ engine.remove(runtimeId); engineIds.delete(localId); engineState.delete(localId); }
    }
    for(const o of state.objects){
      let runtimeId=engineIds.get(o.id);
      if(!runtimeId){
        if(o.type==="rect") runtimeId=engine.addRectangle(o.name,o.x,o.y,o.w,o.h,o.fill);
        else if(o.type==="ellipse") runtimeId=engine.addEllipse(o.name,o.x,o.y,o.w,o.h,o.fill);
        else if(o.type==="text") runtimeId=engine.addText(o.name,o.text,o.x,o.y,o.fontSize,o.fill);
        else if(o.type==="image"){
          const response=await fetch(o.src), blob=await response.blob();
          const mime=blob.type.toLowerCase();
          if(!["image/png","image/jpeg","image/webp"].includes(mime)) throw new Error("Use PNG, JPEG or WebP images.");
          const bytes=new Uint8Array(await blob.arrayBuffer());
          runtimeId=engine.addImage(o.name,mime,bytes,o.x,o.y,o.w/(o.sourceWidth||o.w),o.h/(o.sourceHeight||o.h));
        }
        if(!runtimeId) throw new Error("Unsupported canvas object.");
        engineIds.set(o.id,runtimeId);
        engineState.set(o.id,clone(o));
        engine.setState(runtimeId,o.visible!==false,false,o.opacity);
        continue;
      }
      const previous=engineState.get(o.id)||{};
      if(["x","y","w","h"].some(k=>o[k]!==previous[k])){
        engine.setTransform(runtimeId,o.x,o.y,o.type==="image"?o.w/(o.sourceWidth||o.w):1,o.type==="image"?o.h/(o.sourceHeight||o.h):1);
        if(o.type==="rect"||o.type==="ellipse") engine.setGeometry(runtimeId,o.w,o.h);
      }
      if(o.fill!==previous.fill && o.type!=="image") engine.setFill(runtimeId,o.fill);
      if(o.text!==previous.text && o.type==="text") engine.setText(runtimeId,o.text);
      if(o.name!==previous.name) engine.setName(runtimeId,o.name);
      if(o.fontSize!==previous.fontSize && o.type==="text") engine.setTextFontSize(runtimeId,o.fontSize);
      if(o.visible!==previous.visible || o.opacity!==previous.opacity)
        engine.setState(runtimeId,o.visible!==false,false,o.opacity);
      engineState.set(o.id,clone(o));
    }
    const selectedId=state.selected?engineIds.get(state.selected):null;
    if(selectedId!==lastEngineSelection){ if(selectedId) engine.select(selectedId); else engine.clearSelection(); lastEngineSelection=selectedId; }
    const order=state.objects.map(o=>engineIds.get(o.id));
    if(order.some((id,index)=>id!==lastEngineOrder[index]) || order.length!==lastEngineOrder.length){
      order.forEach((id,index)=>{ if(id) engine.reorder(id,index); });
      lastEngineOrder=order;
    }
    // Keep a DOM-visible readiness marker so hosts and end-to-end tests can distinguish
    // a rendered object from one that has actually been committed to the Rust runtime.
    artwork.querySelectorAll("[data-id]").forEach(element=>{
      const runtimeId=engineIds.get(element.dataset.id);
      if(runtimeId) element.dataset.runtimeId=String(runtimeId);
      else delete element.dataset.runtimeId;
    });
  }
  async function openEngineArchive(bytes){
    engine=await CreativeStudioEngineBridge.fromArchive(bytes);
    engineInitPromise=Promise.resolve(engine);
    engineIds.clear(); engineState.clear(); lastEngineOrder=[]; lastEngineSelection=null;
    const snapshot=engine.snapshot();
    state.objects=await Promise.all(snapshot.nodes.map(async node=>{
      const id="engine-"+node.id;
      engineIds.set(id,node.id);
      const obj={id,type:node.type,name:node.name,x:node.x,y:node.y,w:node.w,h:node.h,fill:node.fill,opacity:node.opacity,text:node.text||"",fontSize:node.fontSize||48,src:"",visible:node.visible!==false};
      if(node.type==="image" && node.resourceId){
        const bytes=engine.resourceBytes(node.resourceId);
        const mime=engine.resourceMime(node.resourceId);
        let binary=""; bytes.forEach(value=>binary+=String.fromCharCode(value));
        obj.src="data:"+mime+";base64,"+btoa(binary);
        const decoded=new Image();decoded.src=obj.src;await decoded.decode();
        obj.sourceWidth=decoded.naturalWidth;obj.sourceHeight=decoded.naturalHeight;
        obj.w=node.w*decoded.naturalWidth;obj.h=node.h*decoded.naturalHeight;
      }
      engineState.set(id,clone(obj));
      return obj;
    }));
    state.selected=null;
    render();
  }
  function toast(message){ const el=$("toast"); el.textContent=message; el.classList.add("show"); clearTimeout(toastTimer); toastTimer=setTimeout(()=>el.classList.remove("show"),2100); }
  function snapshot(){ state.history.push(JSON.stringify({objects:state.objects,background:state.background,name:state.name})); if(state.history.length>60)state.history.shift(); state.future=[]; updateHistoryButtons(); }
  function updateHistoryButtons(){ $("undoBtn").disabled=!state.history.length; $("redoBtn").disabled=!state.future.length; }
  function restore(raw){ const data=JSON.parse(raw); state.objects=data.objects;state.background=data.background;state.name=data.name;state.selected=null;render(); }
  function undo(){ if(!state.history.length)return;state.future.push(JSON.stringify({objects:state.objects,background:state.background,name:state.name}));restore(state.history.pop());updateHistoryButtons(); }
  function redo(){ if(!state.future.length)return;state.history.push(JSON.stringify({objects:state.objects,background:state.background,name:state.name}));restore(state.future.pop());updateHistoryButtons(); }
  function setTool(tool){state.tool=tool;document.querySelectorAll("[data-tool]").forEach(b=>b.classList.toggle("active",b.dataset.tool===tool));$("stage").style.cursor=tool==="select"?"default":"crosshair";}
  function addObject(type,x=360,y=240){ snapshot();const obj={id:uid(),type,name:type==="rect"?"Rectangle":type==="ellipse"?"Ellipse":type==="text"?"Text":"Image",x,y,w:type==="text"?300:220,h:type==="text"?72:150,fill:type==="text"?"#252333":"#9276e8",opacity:1,text:type==="text"?"Your idea starts here":"",fontSize:48,src:"",visible:true};state.objects.push(obj);state.selected=obj.id;setTool("select");render();if(type==="text")toast("Text added — edit it in the inspector.");return obj;}
  function renderObject(o){
    if(!o.visible)return null;
    let el;
    if(o.type==="rect")el=svgEl("rect",{x:o.x,y:o.y,width:o.w,height:o.h,rx:Math.min(12,o.w/10,o.h/10),fill:o.fill,opacity:o.opacity});
    else if(o.type==="ellipse")el=svgEl("ellipse",{cx:o.x+o.w/2,cy:o.y+o.h/2,rx:o.w/2,ry:o.h/2,fill:o.fill,opacity:o.opacity});
    else if(o.type==="text"){el=svgEl("text",{x:o.x,y:o.y+o.fontSize,fill:o.fill,"font-size":o.fontSize,"font-family":"DM Sans,Arial,sans-serif","font-weight":"700",opacity:o.opacity});el.textContent=o.text||"Text";}
    else if(o.type==="image"){el=svgEl("image",{x:o.x,y:o.y,width:o.w,height:o.h,href:o.src,preserveAspectRatio:"xMidYMid meet",opacity:o.opacity});}
    if(!el)return null;el.dataset.id=o.id;el.style.cursor="move";return el;
  }
  function renderSelection(o){selectionLayer.replaceChildren();if(!o)return;const box=svgEl("rect",{x:o.x-5,y:o.y-5,width:o.w+10,height:o.h+10,class:"selection-box"});selectionLayer.append(box);[["nw",o.x-5,o.y-5],["ne",o.x+o.w+5,o.y-5],["sw",o.x-5,o.y+o.h+5],["se",o.x+o.w+5,o.y+o.h+5]].forEach(([handle,x,y])=>{const knob=svgEl("circle",{cx:x,cy:y,r:7,class:"selection-handle",tabindex:0,role:"button","aria-label":`Resize ${o.name} ${handle.toUpperCase()}`,"aria-valuetext":`${Math.round(o.w)} by ${Math.round(o.h)} pixels`,"pointer-events":"all"});knob.dataset.resize=handle;knob.style.cursor="nwse-resize";knob.addEventListener("keydown",event=>{if(!["ArrowUp","ArrowDown","ArrowLeft","ArrowRight"].includes(event.key))return;event.preventDefault();const step=event.shiftKey?10:1;const west=handle.includes("w"),north=handle.includes("n");const dx=(event.key==="ArrowRight"?step:event.key==="ArrowLeft"?-step:0),dy=(event.key==="ArrowDown"?step:event.key==="ArrowUp"?-step:0);const old={x:o.x,y:o.y,w:o.w,h:o.h};snapshot();o.w=Math.max(8,o.w+(west?-dx:dx));o.h=Math.max(8,o.h+(north?-dy:dy));if(west)o.x=old.x+old.w-o.w;if(north)o.y=old.y+old.h-o.h;render();});selectionLayer.append(knob);});}
  function render(){ uiRevision++; queueEngineSync(); $("artboard").setAttribute("fill",state.background);artwork.replaceChildren();state.objects.forEach(o=>{const el=renderObject(o);if(el)artwork.append(el);});renderSelection(selected());renderLayers();renderInspector();$("projectName").value=state.name;$("layerCount").textContent=state.objects.length+" OBJECT"+(state.objects.length===1?"":"S");$("selectionStatus").textContent=selected()?selected().name+" selected":"Nothing selected";$("stageHint").classList.toggle("hidden",state.objects.length>0);$("zoomLabel").textContent=Math.round(state.zoom*100)+"%";$("stageShadow").style.width=Math.min(150,state.zoom*100)+"%";}
  function renderLayers(){const list=$("layerList");list.replaceChildren();if(!state.objects.length){const empty=document.createElement("div");empty.className="empty-layers";empty.textContent="Your layers will appear here.";list.append(empty);return;}[...state.objects].reverse().forEach(o=>{const row=document.createElement("div");row.className="layer-item"+(o.id===state.selected?" selected":"");row.setAttribute("role","group");row.setAttribute("aria-label",`Layer ${o.name}`);const select=document.createElement("button");select.type="button";select.className="layer-select";select.setAttribute("aria-pressed",String(o.id===state.selected));select.setAttribute("aria-label",`Select layer ${o.name}`);const selectLayer=()=>{state.selected=o.id;render();};select.addEventListener("click",selectLayer);const icon=document.createElement("span");icon.className="layer-icon";icon.textContent=o.type==="rect"?"▱":o.type==="ellipse"?"◯":o.type==="text"?"T":"▧";const name=document.createElement("span");name.className="layer-name";name.textContent=o.name;select.append(icon,name);const vis=document.createElement("button");vis.type="button";vis.className="layer-visibility";vis.textContent=o.visible?"◉":"○";vis.title=o.visible?"Hide layer":"Show layer";vis.setAttribute("aria-label",o.visible?`Hide layer ${o.name}`:`Show layer ${o.name}`);vis.setAttribute("aria-pressed",String(o.visible));vis.addEventListener("click",e=>{e.stopPropagation();snapshot();o.visible=!o.visible;render();});row.append(select,vis);list.append(row);});}
  function field(label,id,value,type="text"){const wrap=document.createElement("div");wrap.className="field-group";const l=document.createElement("label");l.textContent=label;l.htmlFor=id;const input=document.createElement("input");input.id=id;input.type=type;input.value=value;wrap.append(l,input);return {wrap,input};}
  function renderInspector(){const root=$("inspectorContent");root.replaceChildren();const o=selected();if(!o){const empty=document.createElement("div");empty.className="inspector-empty";empty.innerHTML='<div class="empty-icon">✳</div><h3>Select an object</h3><p>Choose any layer on your canvas to edit its properties.</p>';root.append(empty);return;}
    const name=field("Layer name","objName",o.name);name.input.addEventListener("change",()=>{snapshot();o.name=esc(name.input.value)||"Untitled layer";render();});root.append(name.wrap);
    if(o.type!=="image"){const colorWrap=document.createElement("div");colorWrap.className="field-group";const label=document.createElement("label");label.textContent=o.type==="text"?"Text color":"Fill";const row=document.createElement("div");row.className="color-row";const color=document.createElement("input");color.type="color";color.value=safeColor(o.fill);const value=document.createElement("span");value.textContent=color.value.toUpperCase();color.addEventListener("input",()=>{o.fill=color.value;value.textContent=color.value.toUpperCase();renderArtworkOnly();});color.addEventListener("pointerdown",snapshot);color.addEventListener("keydown",snapshot);row.append(color,value);colorWrap.append(label,row);root.append(colorWrap);}
    if(o.type==="text"){const text=document.createElement("div");text.className="field-group";const label=document.createElement("label");label.textContent="Content";const area=document.createElement("textarea");area.value=o.text;area.addEventListener("change",()=>{snapshot();o.text=esc(area.value);render();});text.append(label,area);root.append(text);const size=field("Font size","fontSize",o.fontSize,"number");size.input.min="8";size.input.max="240";size.input.addEventListener("change",()=>{snapshot();o.fontSize=Math.max(8,Math.min(240,Number(size.input.value)||48));render();});root.append(size.wrap);}
    const pos=document.createElement("div");pos.className="field-group";const pl=document.createElement("label");pl.textContent="Position & size";pos.append(pl);const grid=document.createElement("div");grid.className="field-row";[["X","x"],["Y","y"],["W","w"],["H","h"]].forEach(([label,key])=>{const f=field(label,key+"Field",Math.round(o[key]),"number");f.input.addEventListener("change",()=>{snapshot();o[key]=Math.max(1,Math.min(5000,Number(f.input.value)||1));render();});grid.append(f.wrap);});pos.append(grid);root.append(pos);
    const opacity=document.createElement("div");opacity.className="field-group";const ol=document.createElement("label");ol.textContent="Opacity · "+Math.round(o.opacity*100)+"%";const range=document.createElement("input");range.type="range";range.min="0";range.max="100";range.value=Math.round(o.opacity*100);range.addEventListener("pointerdown",snapshot);range.addEventListener("keydown",snapshot);range.addEventListener("input",()=>{o.opacity=Number(range.value)/100;ol.textContent="Opacity · "+range.value+"%";renderArtworkOnly();});opacity.append(ol,range);root.append(opacity);
    const actions=document.createElement("div");actions.className="inspector-actions";const up=document.createElement("button");up.className="small-action";up.textContent="Bring forward";up.addEventListener("click",()=>moveLayer(1));const down=document.createElement("button");down.className="small-action";down.textContent="Send back";down.addEventListener("click",()=>moveLayer(-1));const del=document.createElement("button");del.className="small-action danger";del.textContent="Delete";del.addEventListener("click",deleteSelected);actions.append(up,down,del);root.append(actions);
  }
  function renderArtworkOnly(){uiRevision++;queueEngineSync();artwork.replaceChildren();state.objects.forEach(o=>{const el=renderObject(o);if(el)artwork.append(el);});}
  function moveLayer(direction){const i=state.objects.findIndex(o=>o.id===state.selected);const j=i+direction;if(i<0||j<0||j>=state.objects.length)return;snapshot();[state.objects[i],state.objects[j]]=[state.objects[j],state.objects[i]];render();}
  function deleteSelected(){if(!selected())return;snapshot();state.objects=state.objects.filter(o=>o.id!==state.selected);state.selected=null;render();}
  function point(evt){const p=stage.createSVGPoint();p.x=evt.clientX;p.y=evt.clientY;return p.matrixTransform(stage.getScreenCTM().inverse());}
  stage.addEventListener("pointerdown",evt=>{const resizeTarget=evt.target.closest("[data-resize]");const target=evt.target.closest("[data-id]");if(state.tool!=="select"){const p=point(evt);if(state.tool==="rect"||state.tool==="ellipse")addObject(state.tool,Math.max(0,p.x-110),Math.max(0,p.y-75));else if(state.tool==="text")addObject("text",p.x,p.y);return;}if(resizeTarget&&selected()){const obj=selected();state.drag={id:obj.id,start:point(evt),x:obj.x,y:obj.y,w:obj.w,h:obj.h,mode:"resize",handle:resizeTarget.dataset.resize,moved:false,engineGesture:false};stage.setPointerCapture(evt.pointerId);return;}const p=point(evt);if(target){const id=target.dataset.id;const obj=state.objects.find(x=>x.id===id);if(!obj)return;state.selected=id;state.drag={id,start:p,x:obj.x,y:obj.y,w:obj.w,h:obj.h,mode:"move",moved:false,engineGesture:false};stage.setPointerCapture(evt.pointerId);if(engine){const runtimeId=engineIds.get(id);if(runtimeId){const hit=engine.pointerDown(p.x,p.y,obj.type==="text"||obj.type==="image"?runtimeId:0n);const resolved=[...engineIds].find(([,value])=>value===hit)?.[0];if(resolved){const hitObject=state.objects.find(x=>x.id===resolved);state.selected=resolved;if(hitObject){state.drag.id=resolved;state.drag.x=hitObject.x;state.drag.y=hitObject.y;state.drag.w=hitObject.w;state.drag.h=hitObject.h;}state.drag.engineGesture=true;}else{state.drag.engineGesture=false;}lastEngineSelection=hit||null;}}render();}else{state.selected=null;if(engine){engine.pointerDown(p.x,p.y,0n);lastEngineSelection=null;}render();}});
  stage.addEventListener("pointermove",evt=>{if(!state.drag)return;const p=point(evt),o=state.objects.find(x=>x.id===state.drag.id);if(!o)return;const dx=p.x-state.drag.start.x,dy=p.y-state.drag.start.y;if(Math.abs(dx)+Math.abs(dy)>1)state.drag.moved=true;if(state.drag.mode==="resize"){const west=state.drag.handle.includes("w"),north=state.drag.handle.includes("n");o.w=Math.max(8,state.drag.w+(west?-dx:dx));o.h=Math.max(8,state.drag.h+(north?-dy:dy));if(west)o.x=state.drag.x+state.drag.w-o.w;if(north)o.y=state.drag.y+state.drag.h-o.h;}else{o.x=state.drag.x+dx;o.y=state.drag.y+dy;if(state.drag.engineGesture&&engine){try{engine.pointerMove(p.x,p.y);}catch(error){console.error("Runtime canvas preview failed",error);cancelCanvasDrag();render();toast("Canvas gesture was cancelled because the runtime changed.");return;}}}renderArtworkOnly();renderSelection(o);});
  stage.addEventListener("pointerup",()=>{if(state.drag?.engineGesture&&engine){try{engine.pointerUp();const o=state.objects.find(x=>x.id===state.drag.id);if(o)engineState.set(o.id,clone(o));lastEngineSelection=engineIds.get(state.selected)||null;}catch(error){console.error("Runtime canvas commit failed",error);const o=state.objects.find(x=>x.id===state.drag.id);if(o)Object.assign(o,{x:state.drag.x,y:state.drag.y,w:state.drag.w,h:state.drag.h});state.drag.moved=false;toast("Canvas gesture was rolled back because the runtime changed.");}}if(state.drag?.moved){const o=state.objects.find(x=>x.id===state.drag.id);if(o){const final={x:o.x,y:o.y,w:o.w,h:o.h};Object.assign(o,{x:state.drag.x,y:state.drag.y,w:state.drag.w,h:state.drag.h});snapshot();Object.assign(o,final);}}state.drag=null;render();});
  function cancelCanvasDrag(){if(!state.drag)return;const o=state.objects.find(x=>x.id===state.drag.id);if(o)Object.assign(o,{x:state.drag.x,y:state.drag.y,w:state.drag.w,h:state.drag.h});if(state.drag.engineGesture&&engine){engine.cancelPointer();lastEngineSelection=engineIds.get(state.selected)||null;}state.drag=null;}
  stage.addEventListener("pointercancel",()=>{cancelCanvasDrag();render();});
  stage.addEventListener("lostpointercapture",()=>{if(state.drag){cancelCanvasDrag();render();}});
  window.addEventListener("blur",()=>{if(state.drag){cancelCanvasDrag();render();}});
  document.querySelectorAll("[data-tool]").forEach(b=>b.addEventListener("click",()=>setTool(b.dataset.tool)));
  $("imageTool").addEventListener("click",()=>$("imageInput").click());
  $("imageInput").addEventListener("change",evt=>{const file=evt.target.files?.[0];if(!file)return;if(file.size>12*1024*1024){toast("Image is too large (12 MB max).");return;}const reader=new FileReader();reader.onload=()=>{snapshot();const img=new Image();img.onload=()=>{const scale=Math.min(1,500/img.width,360/img.height);const o={id:uid(),type:"image",name:file.name.slice(0,80),x:350,y:220,w:img.width*scale,h:img.height*scale,sourceWidth:img.width,sourceHeight:img.height,fill:"#ffffff",opacity:1,text:"",fontSize:48,src:reader.result,visible:true};state.objects.push(o);state.selected=o.id;render();toast("Image added to your canvas.");};img.src=reader.result;};reader.readAsDataURL(file);evt.target.value="";});
  $("addLayerBtn").addEventListener("click",()=>addObject("rect"));$("newProjectBtn").addEventListener("click",newProject);$("clearSelectionBtn").addEventListener("click",()=>{state.selected=null;render();});
  $("projectName").addEventListener("change",e=>{snapshot();state.name=esc(e.target.value)||"Untitled design";});
  $("bgColor").addEventListener("pointerdown",snapshot);$("bgColor").addEventListener("keydown",snapshot);$("bgColor").addEventListener("input",e=>{state.background=e.target.value;$("artboard").setAttribute("fill",state.background);});
  $("undoBtn").addEventListener("click",undo);$("redoBtn").addEventListener("click",redo);
  $("zoomIn").addEventListener("click",()=>{state.zoom=Math.min(1.5,state.zoom+.1);render();});$("zoomOut").addEventListener("click",()=>{state.zoom=Math.max(.5,state.zoom-.1);render();});$("fitCanvas").addEventListener("click",()=>{state.zoom=1;render();});
  function download(name,data,type){const a=document.createElement("a"),url=URL.createObjectURL(new Blob([data],{type}));a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}
  function projectData(){return {format:"NOVARIS-CREATIVE-STUDIO",version:1,name:state.name,canvas:{width:1200,height:800,background:state.background},objects:state.objects};}
  $("saveBtn").addEventListener("click",async()=>{try{await syncEngine();const bytes=engine.saveProject();download((state.name||"creative-project").replace(/[^a-z0-9-_]+/gi,"-")+".nvcs",bytes,"application/octet-stream");toast("Native Creative Studio project saved.");}catch(error){console.error(error);toast("Could not save the engine project.");}});
  function exportSvg(){const cloneSvg=stage.cloneNode(true);cloneSvg.querySelector("#selectionLayer")?.remove();cloneSvg.setAttribute("xmlns",NS);cloneSvg.setAttribute("width","1200");cloneSvg.setAttribute("height","800");return new XMLSerializer().serializeToString(cloneSvg);}
  $("exportBtn").addEventListener("click",()=>{const svg=exportSvg(),blob=new Blob([svg],{type:"image/svg+xml;charset=utf-8"}),url=URL.createObjectURL(blob),img=new Image();img.onload=()=>{const canvas=document.createElement("canvas");canvas.width=1200;canvas.height=800;const ctx=canvas.getContext("2d");ctx.drawImage(img,0,0);canvas.toBlob(png=>{if(!png){toast("PNG export failed.");return;}const a=document.createElement("a");a.href=URL.createObjectURL(png);a.download=(state.name||"creative-design").replace(/[^a-z0-9-_]+/gi,"-")+".png";a.click();URL.revokeObjectURL(a.href);toast("PNG exported at 1200 × 800.");URL.revokeObjectURL(url);}, "image/png");};img.onerror=()=>{toast("Could not export this design.");URL.revokeObjectURL(url);};img.src=url;});
  function newProject(){if(state.objects.length&&!confirm("Start a new project? Save your current work first if you need it."))return;snapshot();state.objects=[];state.selected=null;state.background="#ffffff";state.name="Untitled design";state.zoom=1;render();toast("New canvas ready.");}
  $("newProjectBtn").title="New project";
  const openBtn=document.createElement("button");openBtn.className="button secondary";openBtn.textContent="Open";openBtn.title="Open a saved .novaris.json project";$("saveBtn").before(openBtn);openBtn.addEventListener("click",()=>$("projectInput").click());
  $("projectInput").addEventListener("change",evt=>{const file=evt.target.files?.[0];if(!file)return;if(file.name.toLowerCase().endsWith(".nvcs")){file.arrayBuffer().then(bytes=>openEngineArchive(new Uint8Array(bytes))).then(()=>toast("Native project opened.")).catch(error=>{console.error(error);toast("Could not open native project.");});evt.target.value="";return;}const reader=new FileReader();reader.onload=()=>{try{const data=JSON.parse(reader.result);if(data.format!=="NOVARIS-CREATIVE-STUDIO"||!Array.isArray(data.objects)||data.objects.length>500)throw Error("Unsupported project file");const objects=data.objects.map(o=>{if(!["rect","ellipse","text","image"].includes(o.type)||![o.x,o.y,o.w,o.h,o.opacity].every(Number.isFinite)||o.w<=0||o.h<=0||o.opacity<0||o.opacity>1)throw Error("Invalid object data");if(o.type==="image"&&(typeof o.src!=="string"||!/^data:image\/(png|jpeg|webp|svg\+xml);base64,/i.test(o.src)||o.src.length>16*1024*1024))throw Error("Invalid image data");return {...o,id:uid(),name:esc(o.name),fill:safeColor(o.fill),visible:o.visible!==false};});snapshot();state.objects=objects;state.background=safeColor(data.canvas?.background||"#ffffff");state.name=esc(data.name)||"Imported design";state.selected=null;render();toast("Project opened successfully.");}catch(e){toast("Could not open that project file.");} };reader.readAsText(file);evt.target.value="";});
  $("mobileMenu").addEventListener("click",()=>{const left=$("layersPanel"),right=$("inspectorPanel");if(left.classList.contains("open")){left.classList.remove("open");right.classList.add("open");}else if(right.classList.contains("open")){right.classList.remove("open");}else left.classList.add("open");});
  window.addEventListener("keydown",e=>{if(e.target.matches("input,textarea"))return;if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="z"){e.preventDefault();e.shiftKey?redo():undo();return;}if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="y"){e.preventDefault();redo();return;}if(e.key==="Delete"||e.key==="Backspace"){deleteSelected();return;}const keys={v:"select",r:"rect",o:"ellipse",t:"text"};if(keys[e.key.toLowerCase()])setTool(keys[e.key.toLowerCase()]);if(e.key==="Escape"){cancelCanvasDrag();state.selected=null;render();}});
  render();setTool("select");
  syncEngine().then(()=>toast("Rust creative engine connected.")).catch(error=>{engineSyncFailed=true;console.warn("WASM package unavailable; editor is in local preview mode.",error);toast("Build the WASM package to enable engine-backed projects.");});
  if ("serviceWorker" in navigator) navigator.serviceWorker.register("./service-worker.js").catch(error=>console.warn("Offline app shell registration failed.",error));
})();