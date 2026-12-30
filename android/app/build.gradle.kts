plugins { id("com.android.application") }

android {
    namespace = "ai.novaris.creativestudio"
    compileSdk = 35

    defaultConfig {
        applicationId = "ai.novaris.creativestudio"
        minSdk = 23
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/web-assets"))

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

val buildWebWasm by tasks.registering(Exec::class) {
    workingDir(rootProject.file(".."))
    commandLine("sh", "web/build-wasm.sh")
}

val syncWebAssets by tasks.registering(Sync::class) {
    from(rootProject.file("../web"))
    into(layout.buildDirectory.dir("generated/web-assets/creative-studio"))
    exclude("tests/**", "README.md", "build-wasm.sh")
    dependsOn(buildWebWasm)
}

tasks.named("preBuild").configure { dependsOn(syncWebAssets) }

dependencies {
    implementation("androidx.webkit:webkit:1.12.1")
}
