# Markdown Graphics Rendering Smoke Test

This brief is a renderer fixture for Warren's Feed markdown view. It intentionally
uses common graph-authoring fences and adjacent markdown features so we can see
which blocks render as diagrams, which fall back to highlighted code, and whether
layout remains stable in the brief viewer.

## Mermaid Flowchart

```mermaid
flowchart LR
    A[Inbox message] --> B{Needs action?}
    B -- no --> C[Post brief]
    B -- yes --> D[Create task]
    D --> E{Outward send?}
    E -- yes --> F[Approval queue]
    E -- no --> G[Run internal work]
    F --> H[Human edits and approves]
    H --> I[Actuator sends]
```

## Mermaid Sequence

```mermaid
sequenceDiagram
    participant Human
    participant Warren UI
    participant Core
    participant Agent
    Human->>Warren UI: opens Feed
    Warren UI->>Core: list_briefs(vendeai)
    Core-->>Warren UI: unread graph test brief
    Human->>Warren UI: opens brief
    Warren UI->>Agent: no call
    Note over Warren UI,Agent: Briefs are read-only.
```

## Mermaid State Diagram

```mermaid
stateDiagram-v2
    [*] --> Unread
    Unread --> Read: mark_read
    Read --> Unread: mark_unread
    Read --> Removed: delete
    Removed --> [*]
```

## Mermaid Pie

```mermaid
pie showData
    title Renderer fixture coverage
    "Mermaid" : 4
    "DOT" : 1
    "PlantUML" : 1
    "Vega-Lite" : 1
    "Markdown tables" : 1
```

## Graphviz DOT

```dot
digraph approvals {
    rankdir=LR;
    node [shape=box, style="rounded"];
    draft -> queue -> edit -> approve -> execute;
    queue -> reject;
}
```

## PlantUML

```plantuml
@startuml
actor Human
rectangle "Warren UI" as UI
database "Workspace Feed" as Feed
Human --> UI : inspect brief
UI --> Feed : read markdown body
Feed --> UI : graph fixture
@enduml
```

## Vega-Lite

```vega-lite
{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "description": "Small bar chart for markdown renderer testing.",
  "data": {
    "values": [
      {"kind": "tasks", "count": 8},
      {"kind": "approvals", "count": 3},
      {"kind": "briefs", "count": 5}
    ]
  },
  "mark": "bar",
  "encoding": {
    "x": {"field": "kind", "type": "nominal"},
    "y": {"field": "count", "type": "quantitative"},
    "color": {"field": "kind", "type": "nominal"}
  }
}
```

## Markdown Table

| Utility | Expected renderer behavior | Fallback should be acceptable |
|---|---|---|
| `mermaid` | diagram | highlighted code |
| `dot` | graph | highlighted code |
| `plantuml` | diagram | highlighted code |
| `vega-lite` | chart | highlighted JSON |

## Inline Checks

- Inline code should remain crisp: `warren feed show vendeai <brief_id>`.
- Links should be styled normally: [Mermaid syntax](https://mermaid.js.org/intro/).
- A nested list should keep indentation:
  - first child
  - second child with `code`
