/** How far a run over the books has come. */
export function Progress({ label, value, max, hint }: Readonly<{ label: string; value: number; max: number; hint?: string }>) {
  return (
    <div className='flex flex-col gap-1.5'>
      <p role='status' className='tabular text-sm'>
        {label}
      </p>
      {/* The line above says it to a screen reader. */}
      <progress aria-hidden className='h-2 w-full accent-primary' value={value} max={max} />
      {hint ? <p className='text-sm text-muted-foreground'>{hint}</p> : null}
    </div>
  );
}
