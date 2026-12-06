// Herb's Remixer for Android: one module, app/. The Rust core (hrx-ffi) is built by ../scripts/android/build-core.sh
// before every build, into app/build/core.
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "herbs-remixer"
include(":app")
