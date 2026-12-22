package dev.ferrux.theatre

import dev.ferrux.FerruxActivity
import dev.ferrux.custom.Drawings

class MainActivity : FerruxActivity() {
    override val drawings get() = Drawings.all
}
