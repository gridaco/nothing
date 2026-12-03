# Reading questions

Every scene is 640 × 360. Give the scene coordinates of the origin of the drawable marked `<!-- ? -->`, unless the question asks for something else. Text metrics: a character advances 0.6 × `font-size`, the ascent is 0.8 × `font-size` and the descent 0.2 × `font-size`. Paint is omitted from the snippets.

**Q1**

```xml
<shape translate-x="100" translate-y="50">
  <rect offset-x="20" offset-y="10" width="200" height="100"/>
  <shape u="1" translate-x="-10"><circle r="4"/></shape>   <!-- ? -->
</shape>
```

**Q2**

```xml
<shape>
  <polyline points="0,0 100,0 100,100"/>
  <shape vertex="1.5" orient="auto" translate-y="-10"><circle r="4"/></shape>   <!-- ? -->
</shape>
```

**Q3**

```xml
<scene width="640" height="360">
  <group translate-x="30">
    <shape u="0.5" v="0.5"><circle r="4"/></shape>   <!-- ? -->
  </group>
</scene>
```

**Q4**

```xml
<shape>
  <rect width="100" height="100"/>
  <shape along="0.375"><circle r="4"/></shape>   <!-- ? -->
</shape>
```

**Q5** Two answers.

```xml
<shape translate-x="100" translate-y="200">
  <text x="0" y="0" font-family="PT Serif" font-size="50">abcd</text>
  <shape u="0.5" v="1"><circle r="4"/></shape>   <!-- ? first -->
  <shape u="1"><circle r="4"/></shape>           <!-- ? second -->
</shape>
```

**Q6** List the three shapes in the order they paint, first to last: A, B and the host.

```xml
<shape>
  <shape><circle r="40"/></shape>            <!-- A -->
  <rect width="100" height="100"/>
  <shape u="1"><circle r="10"/></shape>      <!-- B -->
</shape>
```

**Q7** Where is the dot, and is anything reported?

```xml
<shape translate-x="200" translate-y="100">
  <line x1="0" y1="0" x2="80" y2="0"/>
  <shape along="0.5" u="1"><circle r="4"/></shape>   <!-- ? -->
</shape>
```

**Q8**

```xml
<shape translate-x="300" translate-y="180">
  <circle r="50"/>
  <shape along="1.25"><circle r="4"/></shape>   <!-- ? -->
</shape>
```
