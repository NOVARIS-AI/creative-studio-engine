// Optional Rust/WASM adapter. Build the package with: sh web/build-wasm.sh
export class CreativeStudioEngineBridge {
  constructor(runtime, module) {
    this.runtime = runtime;
    this.module = module;
  }

  static async create(width = 1200, height = 800) {
    const wasm = await import("./pkg/creative_studio_engine.js");
    await wasm.default();
    return new CreativeStudioEngineBridge(new wasm.CreativeStudioRuntime(width, height), wasm);
  }

  static async fromArchive(bytes) {
    const wasm = await import("./pkg/creative_studio_engine.js");
    await wasm.default();
    return new CreativeStudioEngineBridge(wasm.CreativeStudioRuntime.fromArchive(bytes), wasm);
  }

  get revision() { return this.runtime.revision(); }
  snapshot() { return JSON.parse(this.runtime.sceneSnapshot()); }
  addRectangle(name, x, y, width, height, fill) { return this.runtime.addRectangle(name, x, y, width, height, fill); }
  addEllipse(name, x, y, width, height, fill) { return this.runtime.addEllipse(name, x, y, width, height, fill); }
  addText(name, content, x, y, fontSize, color) { return this.runtime.addText(name, content, x, y, fontSize, color); }
  addImage(name, mime, bytes, x, y, scaleX, scaleY) { return this.runtime.addImage(name, mime, bytes, x, y, scaleX, scaleY); }
  setTransform(id, x, y, scaleX = 1, scaleY = 1, rotation = 0) {
    return this.runtime.setNodeTransform(id, x, y, scaleX, scaleY, rotation);
  }
  setState(id, visible, locked, opacity) { return this.runtime.setNodeState(id, visible, locked, opacity); }
  setFill(id, color) { return this.runtime.setNodeFill(id, color); }
  setText(id, content) { return this.runtime.setText(id, content); }
  setTextFontSize(id, size) { return this.runtime.setTextFontSize(id, size); }
  setName(id, name) { return this.runtime.setNodeName(id, name); }
  setGeometry(id, width, height) { return this.runtime.setNodeGeometry(id, width, height); }
  pointerDown(x, y, hostHitNodeId = 0n) { return this.runtime.pointerDown(x, y, hostHitNodeId); }
  pointerMove(x, y) { return this.runtime.pointerMove(x, y); }
  pointerUp() { return this.runtime.pointerUp(); }
  cancelPointer() { return this.runtime.cancelPointer(); }
  select(id) { return this.runtime.select(id); }
  clearSelection() { return this.runtime.clearSelection(); }
  reorder(id, index) { return this.runtime.reorder(id, index); }
  remove(id) { return this.runtime.remove(id); }
  // wasm-bindgen maps Rust u64 parameters to BigInt. Archive JSON snapshots
  // expose resource IDs as JS numbers, so normalize at this boundary.
  resourceBytes(id) { return this.runtime.resourceBytes(BigInt(id)); }
  resourceMime(id) { return this.runtime.resourceMime(BigInt(id)); }
  saveProject() { return this.runtime.saveProject(); }
}
