package dev.ferrux.gradle

import org.gradle.api.GradleException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class AbiTest {
    @Test
    fun withoutABuildRequestTheDefaultIsArm() {
        assertEquals(Abi.Arm64, Abi.forBuild(release = false, requested = null))
    }

    @Test
    fun aDebugBuildTakesTheRequestedAbi() {
        assertEquals(Abi.X86_64, Abi.forBuild(release = false, requested = "x86_64"))
        assertEquals(Abi.Arm64, Abi.forBuild(release = false, requested = "arm64-v8a"))
    }

    @Test
    fun anInjectedListTakesTheFirstSupportedAbi() {
        assertEquals(Abi.X86_64, Abi.forBuild(release = false, requested = "armeabi-v7a, x86_64, arm64-v8a"))
        assertEquals(Abi.Arm64, Abi.forBuild(release = false, requested = "arm64-v8a,x86_64"))
    }

    @Test
    fun aReleaseIsAlwaysArm() {
        assertEquals(Abi.Arm64, Abi.forBuild(release = true, requested = "x86_64"))
        assertEquals(Abi.Arm64, Abi.forBuild(release = true, requested = "armeabi-v7a"))
    }

    @Test
    fun anUnknownAbiSaysWhatToDo() {
        val error = assertThrows(GradleException::class.java) { Abi.choose("armeabi-v7a") }
        assertEquals(
            "Ferrux does not build ABI 'armeabi-v7a': use arm64-v8a or x86_64. " +
                "Set -Pferrux.abi=arm64-v8a or -Pferrux.abi=x86_64, and add the Rust target " +
                "with `rustup target add aarch64-linux-android` or " +
                "`rustup target add x86_64-linux-android`.",
            error.message,
        )
    }

    @Test
    fun everyAbiCarriesItsRustMapping() {
        assertEquals(
            listOf("arm64-v8a", "aarch64-linux-android", "aarch64-linux-android", "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"),
            Abi.Arm64.mapping(),
        )
        assertEquals(
            listOf("x86_64", "x86_64-linux-android", "x86_64-linux-android", "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER"),
            Abi.X86_64.mapping(),
        )
    }

    private fun Abi.mapping() = listOf(tag, triple, clang, linker)
}
