plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose)
    id("dev.ferrux.rust")
}

android {
    namespace = "dev.ferrux.theatre"
    compileSdk { version = release(37) }
    ndkVersion = libs.versions.ndk.get()
    defaultConfig {
        applicationId = "dev.ferrux.theatre"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
}

dependencies {
    implementation(project(":ferrux"))
    implementation(project(":ferrux-chart"))
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
}

rust {
    library = "theatre"
    target = layout.projectDirectory.dir("../../../target")
    bindings = "bindings"
}
