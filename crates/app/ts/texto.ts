/** Escapa texto para interpolar em HTML. */
export const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** Para comparar buscas: sem acento e em minúsculas ("Admissão" → "admissao"). */
export const normalizar = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const dois = (n: number) => String(Math.trunc(n)).padStart(2, "0");

/** Tempo desde o início da gravação: `mm:ss`, ou `h:mm:ss` a partir de uma hora. */
export function hora(ms: number): string {
  const s = Math.floor(ms / 1000);
  const h = Math.floor(s / 3600);
  return h ? `${h}:${dois((s / 60) % 60)}:${dois(s % 60)}` : `${dois(s / 60)}:${dois(s % 60)}`;
}

/** Duração por extenso curto: "1 min 02 s", "45 s". */
export function duracao(ms: number): string {
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${dois(s % 60)} s`;
}

/** "04/12 às 10:31" de uma data ISO. */
export function quando(iso: string): string {
  const d = new Date(iso);
  if (isNaN(d.getTime())) return "";
  return `${dois(d.getDate())}/${dois(d.getMonth() + 1)} às ${dois(d.getHours())}:${dois(d.getMinutes())}`;
}
