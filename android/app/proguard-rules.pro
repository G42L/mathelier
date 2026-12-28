# Rust finds these by name.
-keep class io.github.g42l.mathelier.cas.NativeCas { native <methods>; }
-keep class io.github.g42l.mathelier.core.NativeCore { native <methods>; }
-keep class io.github.g42l.mathelier.python.NativePython { native <methods>; }
-keep interface io.github.g42l.mathelier.python.PythonHost { *; }
-keepclassmembers class * implements io.github.g42l.mathelier.python.PythonHost {
    void write(java.lang.String, boolean);
    void event(java.lang.String);
    java.lang.String input();
}
