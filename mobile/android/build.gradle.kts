plugins {
    id("com.android.application") version "9.5.3"
}
val workspaceVersion = Regex("""(?m)^version = "(0\.\d+\.0)"$""")
    .find(rootDir.resolve("../../Cargo.toml").readText())!!.groupValues[1]
android {
    namespace = "com.intrepion.signalweft"
    compileSdk = 37
    defaultConfig {
        applicationId = "com.intrepion.signalweft"
        minSdk = 26
        targetSdk = 37
        versionName = workspaceVersion
        versionCode = workspaceVersion.split(".")[1].toInt() + 1
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildTypes {
        release { isMinifyEnabled = false }
    }
    sourceSets.getByName("main").jniLibs.srcDir(
        providers.gradleProperty("signalweftJniDir").orElse("../../target/android-jni").get()
    )
}
