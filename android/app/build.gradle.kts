plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "dev.quire"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "dev.quire"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += "arm64-v8a" }
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.04.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.4")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
}

// Builds libcas_jni.so (Rust + Giac) before the app is packaged.
val buildRust by tasks.registering(Exec::class) {
    val ndk = androidComponents.sdkComponents.ndkDirectory
    workingDir = rootDir.parentFile
    commandLine(
        "cargo", "ndk", "-t", "arm64-v8a", "--platform", "26",
        "-o", file("src/main/jniLibs").path,
        "build", "--release", "-p", "cas-jni",
    )
    doFirst { environment("ANDROID_NDK_HOME", ndk.get().asFile.path) }
}
tasks.named("preBuild") { dependsOn(buildRust) }
