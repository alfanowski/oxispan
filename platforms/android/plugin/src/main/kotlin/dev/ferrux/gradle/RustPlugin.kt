package dev.ferrux.gradle

import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.Property
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.create
import org.gradle.kotlin.dsl.register

/** What an app says about its Rust side, in `rust { }`. */
abstract class RustExtension {
    /** The directory of the app's Cargo.toml: the one above, unless it says otherwise. */
    abstract val crate: DirectoryProperty

    /** The name of the app's library, as cargo writes it in the file: `notes` for `libnotes.so`. */
    abstract val library: Property<String>

    /** Where cargo keeps what it builds: `target` beside the Cargo.toml, unless the crate is in a workspace. */
    abstract val target: DirectoryProperty

    /** The binary that writes the bindings of the app's own components, if it has any. */
    abstract val bindings: Property<String>
}

/** Builds the Rust side of an app with the rest of it, and before that the bindings of its components. */
class RustPlugin : Plugin<Project> {
    override fun apply(project: Project) {
        val rust = project.extensions.create<RustExtension>("rust")
        rust.crate.convention(project.layout.projectDirectory.dir(".."))
        rust.target.convention(rust.crate.dir("target"))
        project.pluginManager.withPlugin("com.android.application") { project.build(rust) }
    }

    private fun Project.build(rust: RustExtension) {
        val bindings = tasks.register<WriteBindings>("writeBindings") {
            crate.set(rust.crate)
            target.set(rust.target)
            binary.set(rust.bindings)
        }
        tasks.named("preBuild").configure { dependsOn(bindings) }

        extensions.configure<ApplicationAndroidComponentsExtension> {
            onVariants { variant ->
                val isRelease = variant.buildType != "debug"
                val targetAbi = Abi.forBuild(isRelease, requestedAbi())
                val cargo = tasks.register<CargoBuild>("cargo${variant.name.replaceFirstChar(Char::uppercase)}") {
                    crate.set(rust.crate)
                    target.set(rust.target)
                    library.set(rust.library)
                    ndk.set(sdkComponents.ndkDirectory)
                    minSdk.set(variant.minSdk.apiLevel)
                    abi.set(targetAbi.tag)
                    release.set(isRelease)
                }
                variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoBuild::libraries)
            }
        }
    }

    /**
     * The ABI the build asks for: `-Pferrux.abi`, else the device Android Studio injects as
     * `android.injected.build.abi` (its comma-separated list goes through [Abi.forBuild]).
     */
    private fun Project.requestedAbi(): String? {
        val explicit = providers.gradleProperty("ferrux.abi")
        if (explicit.isPresent) return explicit.get()
        val injected = providers.gradleProperty("android.injected.build.abi")
        return if (injected.isPresent) injected.get() else null
    }
}
