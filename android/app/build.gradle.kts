// Herb's Remixer for Android: Kotlin and Jetpack Compose over hrx-core (UniFFI Kotlin bindings), as docs/proof.md
// recommends. The screens follow design/ (approved 2026-12-06).
import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("io.github.takahirom.roborazzi")
}

// The version comes from scripts/version.sh: "0.1.57" for versionName, its numbers for versionCode (major, then minor
// and patch in five digits each). A patch of 100000 or more would collide with the next minor, so the build stops.
val appVersion = providers.exec { commandLine("sh", rootProject.file("../scripts/version.sh").path) }.standardOutput.asText.get().trim()
val appCode = run {
    val parts = appVersion.split(".").map { it.toInt() }
    check(parts.size == 3) { "version $appVersion isn't major.minor.patch" }
    val (major, minor, patch) = parts
    check(patch < 100_000 && minor < 100 && major < 200) { "version $appVersion doesn't fit versionCode" }
    major * 10_000_000 + minor * 100_000 + patch
}

// AcoustID's application key, from a file outside the repo (never committed): ACOUSTID_CLIENT_KEY=... in
// ~/Library/Application Support/herbs-remixer/acoustid.env. Without it the app builds and lookups stay off.
val acoustidKey: String = File(System.getProperty("user.home"), "Library/Application Support/herbs-remixer/acoustid.env")
    .takeIf { it.isFile }?.readLines()
    ?.firstOrNull { it.startsWith("ACOUSTID_CLIENT_KEY=") }
    ?.substringAfter("=")?.trim()?.removeSurrounding("\"")?.removeSurrounding("'")
    ?.replace("\\", "\\\\")?.replace("\"", "\\\"").orEmpty()

val buildCore by tasks.registering(Exec::class) {
    description = "Builds hrx-ffi for arm64 and its Kotlin bindings (scripts/android/build-core.sh)."
    commandLine("sh", rootProject.file("../scripts/android/build-core.sh").path)
}
tasks.named("preBuild") { dependsOn(buildCore) }

android {
    namespace = "com.dnklhrzmnn.herbsremixer"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig {
        applicationId = "com.dnklhrzmnn.herbsremixer"
        minSdk = 26
        targetSdk = 36
        versionCode = appCode
        versionName = appVersion
        ndk { abiFilters += listOf("arm64-v8a") }
        buildConfigField("String", "ACOUSTID_CLIENT_KEY", "\"$acoustidKey\"")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // The instrumented test checks the APK's and the core's versions against scripts/version.sh's answer.
        testInstrumentationRunnerArguments["expectedVersion"] = appVersion
    }
    buildTypes {
        // Local builds only, signed with the debug key: the app isn't published.
        release { isMinifyEnabled = false; signingConfig = signingConfigs.getByName("debug") }
    }
    buildFeatures { compose = true; buildConfig = true }
    testOptions {
        animationsDisabled = true
        // Robolectric runs the screens on the Mac for Roborazzi's screenshot tests (no emulator needed).
        unitTests { isIncludeAndroidResources = true }
    }
    // Older checkouts may still have UniFFI bindings for a previous package.
    sourceSets["main"].kotlin.directories += "build/core/kotlin/com/dnklhrzmnn/herbsremixer/core"
    sourceSets["main"].jniLibs.directories += "build/core/jniLibs"
    packaging { jniLibs { useLegacyPackaging = true } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

// Roborazzi's pictures go beside the tests, so a screen piece's PR shows them (src/test/screenshots/).
roborazzi { outputDir.set(file("src/test/screenshots")) }

dependencies {
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-savedstate:2.11.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.0")
    // The screens: Jetpack Compose and Material 3, as in Herb's Cash Flow and Herb's DM for Android.
    val bom = platform("androidx.compose:compose-bom:2026.11.01")
    implementation(bom)
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.13.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    // Screen tests on the Mac: Robolectric runs Compose, Roborazzi records and compares the pictures.
    testImplementation(bom)
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.18.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("io.github.takahirom.roborazzi:roborazzi:1.81.0")
    testImplementation("io.github.takahirom.roborazzi:roborazzi-compose:1.81.0")
    androidTestImplementation(bom)
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}
