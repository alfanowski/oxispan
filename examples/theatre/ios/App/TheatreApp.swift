import Ferrux

@main final class TheatreApp: FerruxApp {
    override var drawings: [any Drawing.Type] { Drawings.all }
}
