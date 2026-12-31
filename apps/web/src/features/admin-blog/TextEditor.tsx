import { useEffect, useId, useRef, useState, type ClipboardEvent, type KeyboardEvent } from 'react';

import { Bold, CircleQuestionMark, Heading, ImagePlus, Italic, Link2, List, ListOrdered, TextQuote, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { LIMITS } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog';
import { Textarea } from '@/components/ui/textarea';

import { IMAGE_TYPES, imageFileOf } from './image-file';
import { ImageDialog } from './ImageDialog';
import { applyEdit, block, emphasis, enter, image, link, pasteOver, type Edit } from './markdown-edits';

type Command = 'bold' | 'italic' | 'heading' | 'link' | 'bullet' | 'number' | 'quote';

const commands: Record<Command, { icon: LucideIcon; edit: (text: string, start: number, end: number) => Edit }> = {
  bold: { icon: Bold, edit: (text, start, end) => emphasis(text, start, end, '**') },
  italic: { icon: Italic, edit: (text, start, end) => emphasis(text, start, end, '*') },
  heading: { icon: Heading, edit: (text, start, end) => block(text, start, end, 'heading') },
  link: { icon: Link2, edit: link },
  bullet: { icon: List, edit: (text, start, end) => block(text, start, end, 'bullet') },
  number: { icon: ListOrdered, edit: (text, start, end) => block(text, start, end, 'number') },
  quote: { icon: TextQuote, edit: (text, start, end) => block(text, start, end, 'quote') },
};

const shortcuts: Partial<Record<string, Command>> = { b: 'bold', i: 'italic', k: 'link' };

/** The Markdown that no button writes, and the one that does, to type by hand. */
function Memo() {
  const { t } = useTranslation('adminBlog');
  const lines = [
    `**${t('memo.bold')}**`,
    `*${t('memo.italic')}*`,
    `## ${t('memo.heading')}`,
    `[${t('memo.link')}](https://…)`,
    `- ${t('memo.list')}`,
    `1. ${t('memo.list')}`,
    `> ${t('memo.quote')}`,
  ];
  return (
    <Dialog>
      <DialogTrigger asChild>
        <Button
          type='button'
          variant='ghost'
          size='icon-sm'
          className='ml-auto max-sm:size-11'
          aria-label={t('toolbar.memo')}
          title={t('toolbar.memo')}
        >
          <CircleQuestionMark aria-hidden />
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t('memo.title')}</DialogTitle>
          <DialogDescription>{t('memo.description')}</DialogDescription>
        </DialogHeader>
        <pre className='overflow-x-auto rounded-lg bg-muted p-3 font-mono text-sm'>{lines.join('\n')}</pre>
        <p className='text-sm font-medium'>{t('memo.table')}</p>
        <pre className='overflow-x-auto rounded-lg bg-muted p-3 font-mono text-sm'>{'| A | B |\n| --- | --- |\n| 1 | 2 |'}</pre>
        <p className='text-sm font-medium'>{t('memo.rule')}</p>
        <pre className='rounded-lg bg-muted p-3 font-mono text-sm'>---</pre>
      </DialogContent>
    </Dialog>
  );
}

interface TextEditorProps {
  postId: string;
  value: string;
  onChange: (value: string) => void;
  /** Why the text was refused. */
  error: string | undefined;
}

/** The text of a Post, plain Markdown, with the buttons and keys that write it. */
export function TextEditor({ postId, value, onChange, error }: Readonly<TextEditorProps>) {
  const { t } = useTranslation('adminBlog');
  const id = useId();
  const textRef = useRef<HTMLTextAreaElement>(null);
  const pickerRef = useRef<HTMLInputElement>(null);
  const [file, setFile] = useState<File | null>(null);
  /** Where the image goes: where the cursor was when it came. */
  const placeRef = useRef<[number, number]>([0, 0]);
  const imageRef = useRef<string>(null);

  // A file dropped beside the text would open in place of the page.
  useEffect(() => {
    const keep = (event: DragEvent) => {
      if (event.dataTransfer?.types.includes('Files')) event.preventDefault();
    };
    globalThis.addEventListener('dragover', keep);
    globalThis.addEventListener('drop', keep);
    return () => {
      globalThis.removeEventListener('dragover', keep);
      globalThis.removeEventListener('drop', keep);
    };
  }, []);

  const didApply = (edit: Edit | null) => {
    if (!edit || !textRef.current) return false;
    applyEdit(textRef.current, edit, onChange);
    return true;
  };
  const run = (command: Command) => {
    const text = textRef.current;
    if (text) didApply(commands[command].edit(text.value, text.selectionStart, text.selectionEnd));
  };
  const take = (taken: File) => {
    const text = textRef.current;
    placeRef.current = text ? [text.selectionStart, text.selectionEnd] : [0, 0];
    setFile(taken);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    const { selectionStart, selectionEnd, value: text } = event.currentTarget;
    const command = (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey ? shortcuts[event.key.toLowerCase()] : undefined;
    if (command) {
      event.preventDefault();
      run(command);
      return;
    }
    const isPlainEnter = event.key === 'Enter' && !event.shiftKey && !event.ctrlKey && !event.metaKey && !event.nativeEvent.isComposing;
    if (isPlainEnter && didApply(enter(text, selectionStart, selectionEnd))) event.preventDefault();
  };
  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const pasted = imageFileOf(event.clipboardData.files);
    // A word processor copies a picture along with the text: the text is what was meant.
    if (pasted && !event.clipboardData.getData('text/plain').trim()) {
      event.preventDefault();
      take(pasted);
      return;
    }
    const { selectionStart, selectionEnd, value: text } = event.currentTarget;
    if (didApply(pasteOver(text, selectionStart, selectionEnd, event.clipboardData.getData('text/plain')))) event.preventDefault();
  };

  const toolbarButton = (command: Command) => {
    const Icon = commands[command].icon;
    return (
      <Button
        key={command}
        type='button'
        variant='ghost'
        size='icon-sm'
        className='max-sm:size-11'
        aria-label={t(`toolbar.${command}`)}
        title={t(`toolbar.${command}`)}
        onClick={() => {
          run(command);
        }}
      >
        <Icon aria-hidden />
      </Button>
    );
  };

  return (
    <div className='flex min-w-0 flex-col gap-2'>
      <label htmlFor={id} className='sr-only'>
        {t('form.body')}
      </label>
      <div role='toolbar' aria-label={t('toolbar.label')} className='flex flex-wrap items-center gap-0.5 rounded-lg bg-muted p-1'>
        {(Object.keys(commands) as Command[]).map((command) => toolbarButton(command))}
        <Button
          type='button'
          variant='ghost'
          size='icon-sm'
          className='max-sm:size-11'
          aria-label={t('toolbar.image')}
          title={t('toolbar.image')}
          onClick={() => {
            pickerRef.current?.click();
          }}
        >
          <ImagePlus aria-hidden />
        </Button>
        <input
          ref={pickerRef}
          type='file'
          accept={IMAGE_TYPES.join(',')}
          className='hidden'
          aria-label={t('toolbar.image')}
          onChange={(event) => {
            const chosen = event.target.files?.[0];
            // So that the same file can be chosen again.
            event.target.value = '';
            if (chosen) take(chosen);
          }}
        />
        <Memo />
      </div>
      <Textarea
        ref={textRef}
        id={id}
        value={value}
        maxLength={LIMITS.postBody}
        aria-invalid={error !== undefined}
        aria-describedby={error === undefined ? `${id}-hint` : `${id}-hint ${id}-error`}
        className='min-h-[28rem] font-mono leading-relaxed lg:max-h-[calc(100dvh-14rem)]'
        onChange={(event) => {
          onChange(event.target.value);
        }}
        onKeyDown={onKeyDown}
        onPaste={onPaste}
        onDrop={(event) => {
          const dropped = imageFileOf(event.dataTransfer.files);
          if (!dropped) return;
          event.preventDefault();
          take(dropped);
        }}
      />
      <p id={`${id}-hint`} className='text-xs text-muted-foreground'>
        {t('form.bodyHint')}
      </p>
      {error === undefined ? null : (
        <p id={`${id}-error`} role='alert' className='text-sm text-destructive'>
          {error}
        </p>
      )}
      <ImageDialog
        postId={postId}
        file={file}
        onAdded={(url, description) => {
          imageRef.current = image(url, description);
          setFile(null);
        }}
        onCancel={() => {
          setFile(null);
        }}
        // Once the dialog has let go of the focus, which it holds while open.
        onClosed={() => {
          const [from, to] = placeRef.current;
          const insert = imageRef.current;
          imageRef.current = null;
          if (insert === null) textRef.current?.focus();
          else didApply({ from, to, insert, select: [from + insert.length, from + insert.length] });
        }}
      />
    </div>
  );
}
