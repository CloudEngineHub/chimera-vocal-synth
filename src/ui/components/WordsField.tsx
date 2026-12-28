import { useRef } from "react";

/**
 * Where the words are typed, in Speak and in Sing: a few lines tall, then as tall as the words up to
 * a limit, then it scrolls. Its height is a hidden copy's (`data-text`, in CSS), so it needs no
 * measuring and no `field-sizing`.
 */
export function WordsField(props: { value: string; onChange: (v: string) => void; onSubmit?: () => void; placeholder: string; label: string; title?: string; lang?: string; spellCheck?: boolean }) {
  const { value, onChange } = props;
  const box = useRef<HTMLTextAreaElement>(null);
  const clear = () => {
    box.current?.focus();
    box.current?.setSelectionRange(0, value.length);
    // as if deleted by hand, so undo brings the words back
    document.execCommand("delete");
    // where that did nothing, whatever it answered
    if (box.current?.value) onChange("");
  };
  return (
    // all of the box is the text's to click, not only its column (the button takes the focus there too)
    <div className="words-field" data-text={value || props.placeholder} onClick={() => box.current?.focus()}>
      <span className="words-prompt" aria-hidden="true">
        &gt;
      </span>
      <textarea
        ref={box}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) props.onSubmit?.();
          e.stopPropagation();
        }}
        rows={1}
        spellCheck={props.spellCheck}
        lang={props.lang}
        aria-label={props.label}
        placeholder={props.placeholder}
        title={props.title}
      />
      {value && (
        <button type="button" className="words-clear" onClick={clear} aria-label="Clear the words" title="Clear">
          ×
        </button>
      )}
    </div>
  );
}
