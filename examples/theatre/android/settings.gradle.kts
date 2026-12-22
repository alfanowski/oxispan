pluginManagement {
    includeBuild("../../../platforms/android/plugin")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
    versionCatalogs {
        create("libs") { from(files("../../../platforms/android/libs.versions.toml")) }
    }
}

rootProject.name = "theatre"

include(":ferrux")
project(":ferrux").projectDir = file("../../../platforms/android")

include(":ferrux-chart")
project(":ferrux-chart").projectDir = file("../../../platforms/android/chart")
