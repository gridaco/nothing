# Answer sheets

Each sheet is an author's whole reply to [the page](brief.md), unedited. Scenes in spellings A and C use names that were not taken, so only the two B authors' scenes open in a current reader. To run one, save it beside artwork named `flourish.svg` and `fleck.svg`. The trial used the [ensō strip](../assets/enso-strip.svg) and the [chevron](../assets/chevron.svg).

![Six authors' scenes: the stretched write-on at frames 9 and 18, then the scattered version at frames 9 and 18](../pictures/authors.webp)

Rows from the top: A small, A mid-size, B small, B mid-size, C small, C mid-size. The pictures were drawn during the study by Nothing with the adapters for all three spellings.

## Spelling A, small model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C110 20 210 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <art-stroke href="./flourish.svg" width="22">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </art-stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C110 20 210 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stamp-stroke stroke-width="14" spacing="9" orient="auto">
      <tip href="./fleck.svg"/>
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stamp-stroke>
  </shape>
</scene>
```

- Q1: x = 40 (the trim keeps a 100-unit piece, from 0 to 100 on the line, so the 100-wide strip maps at scale 1 and its notch lands at x = 40).
- Q2: x = 50, 80, 110 (the trim selects 50 to 130; copies start at 50 and step by 30, and 140 falls outside).
- Q3: The `spacing` attribute, keyed on the `stamp-stroke` element (with its base value supplied on that element).
- Q4: None. Caps do not apply to brush strokes, so the round cap has no effect; the ends of the mark are the ends of the artwork itself.
- GUESSED: The guide does not give the cubic control points for the smooth curve (I chose them), and the base trim `end="0"` was copied from the guide's example rather than specified for brushes.

## Spelling A, mid-size model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 100 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <art-stroke href="./flourish.svg" width="22">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </art-stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 100 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stamp-stroke stroke-width="14" spacing="9" orient="auto">
      <tip href="./fleck.svg"/>
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stamp-stroke>
  </shape>
</scene>
```

- Q1: x = 40 (the strip is fitted to the kept piece 0 to 100, so the notch at 40% of the strip lands at x = 40).
- Q2: The kept piece runs from x = 50 to x = 130, so copies are centered at x = 50, 80 and 110.
- Q3: Key `spacing` on the `stamp-stroke` element, using an `animate` with attributeName="spacing" inside it.
- Q4: None. Caps do not apply to brush strokes, so the ends of the mark are the ends of the artwork, and `stroke-linecap="round"` is ignored.
- GUESSED: The guide did not say whether `animate` on `spacing` is allowed or whether `spacing` can be keyed. It also did not say whether `trim` and `paint` can sit in any order inside the brush elements. I assumed trim goes before paint, and that the path needs no explicit `translate` on the shape.

## Spelling B, small model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C110 20 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="22">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <brush type="stretch" href="./flourish.svg"/>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C110 20 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="14">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <brush type="scatter" href="./fleck.svg" spacing="9" orient="auto"/>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

- Q1: x = 40
- Q2: x = 50, 80, 110
- Q3: The `spacing` attribute on the `brush` element, keyed with an `animate` placed inside that brush.
- Q4: None; the round cap does not apply to a brushed stroke, so the mark ends at the artwork's own ends.
- GUESSED: The cubic control points of the smooth path (C110 20 200 110) were my own choice, since the guide gives no rule for them. Scene 2 sets stroke-width to 14 because the guide says copy height equals stroke-width, and I kept the trim animation unchanged.

## Spelling B, mid-size model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="22">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <brush type="stretch" href="./flourish.svg"/>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="14">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <brush type="scatter" href="./fleck.svg" spacing="9" orient="auto"/>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

- Q1: x = 40 (the 100-wide strip is fitted to the 0 to 100 piece, so the notch lands at x = 40).
- Q2: The piece runs from x = 50 to x = 130, so copies are centered at x = 50, 80 and 110.
- Q3: Key `spacing` on the `brush` element, with an `animate` inside the brush and a base `spacing` attribute set.
- Q4: None from the cap. Caps do not apply to a brushed stroke, so the mark ends where the artwork ends.
- GUESSED: The exact curve control points, and that `spacing` on `brush` can be animated (the guide does not say which properties are animatable). I also guessed that the trim write-on stays in scene 2, since "nothing else changes".

## Spelling C, small model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 40 200 100 290 60"/>
    <stroke stroke-width="1.5" stroke-linecap="butt">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="22" brush-href="./flourish.svg" brush-type="stretch">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 40 200 100 290 60"/>
    <stroke stroke-width="1.5" stroke-linecap="butt">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="14" brush-href="./fleck.svg" brush-type="scatter" brush-spacing="9" brush-orient="auto">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

- Q1: x = 40 (the 100-wide strip is fitted to the 100-unit piece from 0 to 100, so the scale is 1).
- Q2: x = 50, 80, 110 (the piece runs from 50 to 130; copies start at its start and repeat every 30).
- Q3: Key `brush-spacing` on the brushed `stroke` element.
- Q4: None. Caps do not apply to a brushed stroke; the mark's ends are the artwork's own ends.
- GUESSED: The guide does not say whether `brush-spacing` accepts an `animate` track; I inferred it from the general rule that keys go on the owning element.

## Spelling C, mid-size model

SCENE 1

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="22" brush-href="./flourish.svg" brush-type="stretch">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

SCENE 2

```xml
<scene width="320" height="120" frame-rate="24" background="#F5F1E8FF">
  <shape>
    <path d="M30 80 C100 30 200 110 290 60"/>
    <stroke stroke-width="1.5">
      <paint><solid color="#B91C1CFF"/></paint>
    </stroke>
    <stroke stroke-width="14" brush-href="./fleck.svg" brush-type="scatter" brush-spacing="9" brush-orient="auto">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="18" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#1C1917FF"/></paint>
    </stroke>
  </shape>
</scene>
```

- Q1: x = 40 (the trim keeps 0 to 100, the strip is fitted to that piece, so the notch at 40 of 100 lands at 40).
- Q2: Copies are centered at x = 50, 80 and 110 (the piece runs 50 to 130, and the next copy would fall at 140).
- Q3: Key `brush-spacing` with an `animate` element placed directly inside the `stroke` element.
- Q4: None. Caps do not apply to a brushed stroke, so the ends are the artwork's own ends.
- GUESSED: The path's control points are my own choice for "smooth". I assumed `brush-spacing` can be animated and that a `stroke` can carry an `animate` child. I also assumed `fill` can be omitted from the shape and that Scene 2 keeps the same write-on trim.
