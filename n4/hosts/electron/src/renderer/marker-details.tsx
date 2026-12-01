import type { MarkerDetails, MountMarkerDetails } from '@n4/host-kit/viewer';
import { useRef, useState, type FormEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { Dialog, DialogClose, DialogContent, DialogFooter, DialogTitle } from './ui/dialog.tsx';
import { Input, Textarea } from './ui/fields.tsx';

function MarkerDialog({details, opener}: {details: MarkerDetails; opener: HTMLElement | null}) {
  const [open, setOpen] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const note = useRef<HTMLTextAreaElement>(null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving) return;
    const fields = new FormData(event.currentTarget);
    setSaving(true);
    setError('');
    try {
      await details.save({
        label: String(fields.get('label')),
        start: String(fields.get('start')),
        end: String(fields.get('end')),
      });
      setOpen(false);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent
        data-role="marker-details"
        aria-describedby={undefined}
        onOpenAutoFocus={event => {
          event.preventDefault();
          note.current?.focus();
          note.current?.select();
        }}
        onCloseAutoFocus={event => {
          if (!opener?.isConnected) return;
          event.preventDefault();
          opener.focus({preventScroll: true});
        }}
        onKeyDown={event => event.stopPropagation()}
      >
        <DialogTitle>Edit marker</DialogTitle>
        <form className="grid gap-3" onSubmit={submit}>
          <label className="grid gap-1 text-xs font-medium">
            Note
            <Textarea ref={note} name="label" rows={2} placeholder="Add a note…" defaultValue={details.label} />
          </label>
          <details className="rounded-md border border-border px-2 py-1.5">
            <summary className="cursor-pointer text-xs font-medium">
              {details.end ? `Timing · ${details.start} – ${details.end}` : 'Timing · Add an end to mark a range'}
            </summary>
            <div className="mt-2 grid grid-cols-2 gap-2">
              <label className="grid gap-1 text-xs">Start<Input required name="start" autoComplete="off" defaultValue={details.start} /></label>
              <label className="grid gap-1 text-xs">End<Input name="end" autoComplete="off" placeholder="Optional" defaultValue={details.end} /></label>
            </div>
            <p className="mt-1 text-xs text-muted-foreground">Use a frame number or seconds, such as 24 or 1.5s.</p>
          </details>
          {error && <p role="alert" className="text-xs text-destructive">{error}</p>}
          <DialogFooter>
            <DialogClose asChild><button type="button" className="ui-button" data-variant="outline">Cancel</button></DialogClose>
            <button type="submit" className="ui-button" data-variant="default" disabled={saving}>Save</button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export const mountMarkerDetails: MountMarkerDetails = (root, signal) => {
  const node = document.createElement('div');
  root.append(node);
  const react = createRoot(node);
  let sequence = 0;
  signal.addEventListener('abort', () => {
    react.unmount();
    node.remove();
  }, {once: true});
  return details => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    react.render(<MarkerDialog key={++sequence} details={details} opener={opener} />);
  };
};
