# Release builds aren't minified (app/build.gradle.kts), so no rules are needed. UniFFI's bindings call the core
# through JNA by name: keep these if minifying is ever turned on.
-keep class com.sun.jna.** { *; }
-keep class com.herbertcisneros.herbsremixer.core.** { *; }
