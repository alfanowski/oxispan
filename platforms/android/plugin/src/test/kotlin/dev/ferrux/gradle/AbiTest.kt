package dev.ferrux.gradle

import org.gradle.api.GradleException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class AbiTest {
    @Test
    fun aDebugBuildIsForTheDeviceAtHand() {
        assertEquals(Abi.Arm64, Abi.of(release = false, device = null))
        assertEquals(Abi.X86, Abi.of(release = false, device = "x86_64"))
        assertEquals(Abi.X86, Abi.of(release = false, device = "armeabi-v7a, x86_64,arm64-v8a"))
        assertEquals(Abi.Arm64, Abi.of(release = false, device = "arm64-v8a,x86_64"))
    }

    @Test
    fun aReleaseIsForPhones() = assertEquals(Abi.Arm64, Abi.of(release = true, device = "x86_64"))

    @Test
    fun aDeviceThatCannotRunTheAppIsRefusedByName() {
        val refused = assertThrows(GradleException::class.java) { Abi.of(release = false, device = "armeabi-v7a") }
        assertEquals("Ferrux builds for arm64-v8a and x86_64, not for armeabi-v7a", refused.message)
    }

    @Test
    fun cargoFindsTheLinker() = assertEquals("CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER", Abi.X86.linker)
}
