// A test-only app around cy745/fpcalc (fetched by ../fetch.sh into ../.cache/fpcalc). Its instrumented test
// fingerprints every audio file pushed to the app's external files folder and writes the results there as JSON lines.
plugins { id("com.android.application") version "9.5.3" }

val fpcalc = file("../.cache/fpcalc/fpcalc")

android {
    namespace = "proof.remixer"
    compileSdk = 36
    defaultConfig {
        applicationId = "proof.remixer"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.0.1"
        ndk { abiFilters += listOf("arm64-v8a") }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        externalNativeBuild { cmake { arguments += "-DFPCALC_DIR=${fpcalc.absolutePath}" } }
    }
    externalNativeBuild { cmake { path("src/main/cpp/CMakeLists.txt"); version = "3.22.1" } }
    sourceSets["main"].kotlin.directories += fpcalc.resolve("src/main/java").absolutePath
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
