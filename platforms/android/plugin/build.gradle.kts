plugins {
    `kotlin-dsl`
}

dependencies {
    // The app brings the Android plugin itself, and its version is the one that counts.
    compileOnly(libs.android.gradle.api)
}

gradlePlugin {
    plugins.register("rust") {
        id = "dev.ferrux.rust"
        implementationClass = "dev.ferrux.gradle.RustPlugin"
    }
}
