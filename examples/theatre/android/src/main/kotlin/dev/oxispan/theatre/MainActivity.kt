package dev.oxispan.theatre

import dev.oxispan.OxispanActivity
import dev.oxispan.custom.Drawings

class MainActivity : OxispanActivity() {
    override val drawings get() = Drawings.all
}
