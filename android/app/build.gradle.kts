plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The processors to build for; -Pabis=arm64-v8a saves the time for the other.
// Google's libraries support more, which have to be left out.
val abis = (providers.gradleProperty("abis").orNull ?: "arm64-v8a,x86_64").split(",")

android {
    namespace = "io.github.g42l.mathelier"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        // The name on Google Play, which can never change once it is published.
        // The code keeps its own name, the namespace above.
        applicationId = "com.mathelier"
        minSdk = 26
        targetSdk = 36
        versionCode = providers.gradleProperty("build").orNull?.toInt() ?: 1
        versionName = "1.10.0"
        // For the settings screen; the word keeps Android from reading a number.
        manifestPlaceholders["commit"] = "commit " + providers.gradleProperty("commit").getOrElse("")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    if (providers.gradleProperty("bundle").isPresent) {
        // One file with both, for Google Play.
        defaultConfig.ndk.abiFilters += abis
    } else {
        // One APK for phones and one for emulators on Intel computers.
        splits {
            abi {
                isEnable = true
                reset()
                include(*abis.toTypedArray())
                isUniversalApk = false
            }
        }
    }
    // The key for releases comes from the environment; see README.
    val releaseKey = System.getenv("RELEASE_KEYSTORE_FILE")
    signingConfigs {
        if (releaseKey != null) {
            create("release") {
                storeFile = file(releaseKey)
                storePassword = System.getenv("RELEASE_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("RELEASE_KEY_ALIAS")
                keyPassword = System.getenv("RELEASE_KEYSTORE_PASSWORD")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Without the key it can be tested, but not published.
            signingConfig = signingConfigs.getByName(if (releaseKey != null) "release" else "debug")
        }
    }
    // Half the download, at the price of unpacking when it is installed.
    packaging { jniLibs { useLegacyPackaging = true } }
    buildFeatures { compose = true }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all {
            // The tests use the real Rust core and Giac, built for this computer.
            it.jvmArgs("-Djava.library.path=${rootDir.parent}/target/release", "-Xmx2g")
            it.testLogging.exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.04.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.4")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")

    testImplementation(platform("androidx.compose:compose-bom:2026.04.01"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16")
    debugImplementation("androidx.compose.ui:ui-test-manifest")

    androidTestImplementation(platform("androidx.compose:compose-bom:2026.04.01"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
}

// Builds the three Rust libraries, one of them with Giac, before the app is packaged.
val buildRust by tasks.registering(Exec::class) {
    val ndk = androidComponents.sdkComponents.ndkDirectory
    workingDir = rootDir.parentFile
    commandLine(
        "cargo", "ndk", *abis.flatMap { listOf("-t", it) }.toTypedArray(), "--platform", "26",
        "-o", file("src/main/jniLibs").path,
        "build", "--release", "-p", "cas-jni", "-p", "core-jni", "-p", "python-jni",
    )
    doFirst { environment("ANDROID_NDK_HOME", ndk.get().asFile.path) }
}
tasks.named("preBuild") { dependsOn(buildRust) }
