import java.util.Properties

plugins {
    id("com.android.application")
    id("rust")
}

// Application identity, version, and Rust project location, maintained by
// cargo-compost from compost.toml and Cargo.toml.
val compost = Properties().apply {
    rootProject.file("compost.properties").reader().use(::load)
}

android {
    namespace = "com.compost.example"
    sourceSets.getByName("main").res.srcDir("src/main/compost-res")
    compileSdk = 35
    defaultConfig {
        applicationId = compost.getProperty("applicationId")
        minSdk = 24
        targetSdk = 34
        versionCode = compost.getProperty("versionCode").toInt()
        versionName = compost.getProperty("versionName")
        manifestPlaceholders["compostLibName"] = compost.getProperty("libName")
    }
    buildTypes {
        getByName("debug") {
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            isMinifyEnabled = true
            proguardFiles(
                *fileTree(".") { include("**/*.pro") }
                    .plus(getDefaultProguardFile("proguard-android-optimize.txt"))
                    .toList().toTypedArray()
            )
        }
    }
}

rust {
    rootDirRel = compost.getProperty("rustRoot")
    profilingOutput = System.getenv("COMPOST_PROFILING_OUTPUT")
    debugDirtyOverlay = System.getenv("COMPOST_DEBUG_DIRTY_OVERLAY") == "1"
}

dependencies {
    implementation("androidx.activity:activity:1.8.0")
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.6.1")
}

// Plugin module dependencies, maintained by cargo-compost.
apply(from = rootProject.file("compost.build.gradle.kts"))
