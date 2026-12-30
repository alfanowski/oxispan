import Oxispan

@main final class TheatreApp: OxispanApp {
    override var drawings: [any Drawing.Type] { Drawings.all }
}
