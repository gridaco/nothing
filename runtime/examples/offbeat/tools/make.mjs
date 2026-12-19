import { B, P, scene } from "./draw.mjs";
import { snap, still } from "./snap.mjs";
import { grid } from "./tiles.mjs";
import { lines } from "./lines.mjs";
import { hit } from "./hit.mjs";
scene("01-snap", P, grid(snap, 0, lines(false)));
scene("02-grid", P, grid(still(snap), 1, lines(false)));
scene("03-reed", B, lines(true));
scene("04-hit", B, hit);
