package dev.ferrux.gradle

import java.io.File
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.FileSystemOperations
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.Optional
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import org.gradle.process.ExecSpec
import org.gradle.work.DisableCachingByDefault

/** Something that cargo does for an app. It always runs: cargo knows better what is up to date, and says so quickly. */
@DisableCachingByDefault(because = "cargo has a cache of its own")
abstract class Cargo : DefaultTask() {
    @get:Inject
    abstract val processes: ExecOperations

    /** The directory of the app's Cargo.toml. */
    @get:Internal
    abstract val crate: DirectoryProperty

    /** Where cargo keeps what it builds. */
    @get:Internal
    abstract val target: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
    }

    protected fun cargo(vararg arguments: String, more: ExecSpec.() -> Unit = {}) {
        // Android Studio does not read the shell's PATH, where rustup puts cargo.
        val installed = File(System.getProperty("user.home"), ".cargo/bin/cargo")
        processes.exec {
            workingDir(crate.get().asFile)
            commandLine(if (installed.exists()) installed else "cargo", *arguments)
            args("--target-dir", target.get().asFile)
            more()
        }
    }
}

/** Writes the Swift and Kotlin sides of the app's own components, before Kotlin is compiled. */
abstract class WriteBindings : Cargo() {
    @get:Input
    @get:Optional
    abstract val binary: Property<String>

    @TaskAction
    fun write() {
        if (binary.isPresent) cargo("run", "--quiet", "--bin", binary.get())
    }
}

/** Builds the Rust side for one kind of processor. */
abstract class CargoBuild : Cargo() {
    @get:Inject
    abstract val files: FileSystemOperations

    @get:Input
    abstract val library: Property<String>

    @get:Input
    internal abstract val abi: Property<Abi>

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Input
    abstract val release: Property<Boolean>

    @get:OutputDirectory
    abstract val libraries: DirectoryProperty

    @TaskAction
    fun build() {
        val triple = abi.get().triple
        val host = ndk.dir("toolchains/llvm/prebuilt").get().asFile.listFiles().orEmpty().single(File::isDirectory)
        // Only here is the app a shared library, so only here does it say so.
        cargo("rustc", "--lib", "--crate-type", "cdylib", "--target", triple) {
            environment(abi.get().linker, "$host/bin/$triple${minSdk.get()}-clang")
            if (release.get()) args("--release")
        }
        files.sync {
            from(target.dir("$triple/${if (release.get()) "release" else "debug"}")) {
                include("lib${library.get()}.so")
                into(abi.get().tag)
            }
            into(libraries) // The whole of it, so that the library for another processor goes.
            rename { "libferrux.so" } // The name the renderer loads, whatever the app is called.
        }
    }
}
