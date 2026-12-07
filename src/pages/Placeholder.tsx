export function Placeholder({ title, text, stage }: { title: string; text: string; stage: number }) {
  return (
    <div className="page">
      <div className="page-header">
        <h1>{title}</h1>
      </div>
      <div className="empty">
        <p>{text}</p>
        <span className="muted">Kommt in Etappe {stage}.</span>
      </div>
    </div>
  );
}
