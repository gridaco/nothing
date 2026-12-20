# Route Card

An animated route plays twice over a map. The second timeline row starts 14 output frames into the same scene. The film runs at 24 fps and the route is authored at 30 fps. The last route key is written in seconds. [Timeline](composition.timeline) · [Map](map.nothing) · [Route](route.nothing)

Run `just editor examples/route-card` from `runtime/`. Render frames 7, 8, 24, 30, 44, 52, 60, and 76 to compare the row boundaries, the first reveal, and the slipped second use.

Try these edits in a copy of the project.

1. In `route.nothing`, change the polyline point `308,211` to `308,164`. Compare frames 30 and 60, when both uses sample the same moment in the scene. The waypoint follows the third vertex. The arrow still faces along the new route and sits at the end of the painted stroke.
2. Change `#F9DE6680` on the arrow's upper paint. Both uses pick up the color.
3. In `composition.timeline`, change the second row's `in 14` to `in 0`. The first use keeps its timing.

The waypoint's `vertex` counts from zero. The arrow's `along` keys and the moving stroke's `end` keys share a distance along the same path. [Attached drawables](../../../ncf/spec/attached-drawables.md)

The artwork is original to this repository and dedicated under [CC0 1.0](../../LICENSES/CC0-1.0.txt).
