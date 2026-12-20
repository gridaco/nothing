// Adapted from https://r.assistant-ui.com/elements-model-picker.json (MIT, see LICENSE).
import type { ComponentProps } from "react";
import { CheckIcon } from "./icons.tsx";
import { cn, mono, paper } from "./styles.ts";

export interface PickableModel {
  id: string;
  name: string;
  family: string;
  description?: string;
}

export function ModelPicker({
  models,
  selectedId,
  onSelect,
  className,
  ...props
}: Omit<
  ComponentProps<"div">,
  "children" | "models" | "selectedId" | "onSelect"
> & {
  models: readonly PickableModel[];
  selectedId: string;
  onSelect?: (id: string) => void;
}) {
  const families = [...new Set(models.map((model) => model.family))];

  return (
    <div
      data-slot="model-picker"
      className={cn(
        paper,
        "flex w-full flex-col gap-1 rounded-2xl p-2",
        className,
      )}

      {...props}
    >
      {families.map((family) => (
        <div key={family} className="flex flex-col">
          {family && <span className={cn(mono, "text-muted-foreground px-2 pt-2 pb-1")}>{family}</span>}
          {models
            .filter((model) => model.family === family)
            .map((model) => {
              const selected = model.id === selectedId;
              const className = cn(
                "flex items-center gap-2.5 rounded-xl px-2 py-2 text-start transition-colors",
                selected
                  ? "bg-foreground/[0.06]"
                  : onSelect
                    ? "hover:bg-foreground/[0.035]"
                    : undefined,
              );
              const content = (
                <>
                  <span className="flex size-3.5 shrink-0 items-center justify-center">
                    {selected && (
                      <CheckIcon className="text-foreground/70 size-3.5 duration-200" />
                    )}
                  </span>

                  <span className="flex min-w-0 flex-1 flex-col gap-1">
                    <span className="truncate text-[13.5px]">{model.name}</span>
                    {model.description && <span className="text-muted-foreground text-xs">{model.description}</span>}
                  </span>
                </>
              );

              return onSelect ? (
                <button
                  key={model.id}
                  type="button"
                  aria-pressed={selected}
                  onClick={() => onSelect(model.id)}
                  className={className}
                >
                  {content}
                </button>
              ) : (
                <div
                  key={model.id}
                  aria-current={selected ? "true" : undefined}
                  className={className}
                >
                  {content}
                </div>
              );
            })}
        </div>
      ))}
    </div>
  );
}
