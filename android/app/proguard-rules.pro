# Rust finds these by name.
-keep class dev.quire.cas.NativeCas { native <methods>; }
-keep class dev.quire.core.NativeCore { native <methods>; }
-keep class dev.quire.python.NativePython { native <methods>; }
-keep interface dev.quire.python.PythonHost { *; }
-keepclassmembers class * implements dev.quire.python.PythonHost {
    void write(java.lang.String, boolean);
    void event(java.lang.String);
    java.lang.String input();
}
