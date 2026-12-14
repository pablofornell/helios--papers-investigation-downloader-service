// A small but real PDF: pages with text in standard fonts, a table of contents, links, and things that a reader of
// files from strangers must not run. The tests use it too.

export interface PdfOptions {
  title?: string;
  authors?: string;
  pages?: number;
  outline?: boolean;
}

const escape = (text: string) => text.replace(/[^\x20-\x7e]/g, (c) => ({ '–': '-', '’': "'", '“': '"', '”': '"', é: 'e', ø: 'o', ö: 'o', ü: 'u', ń: 'n', ș: 's' })[c] ?? '?').replace(/[\\()]/g, '\\$&');

/** Good enough for line breaks: the mean width of a letter in Times. */
function wrap(text: string, size: number, width: number): string[] {
  const max = Math.floor(width / (size * 0.445));
  const lines: string[] = [];
  let line = '';
  for (const word of text.split(' ')) {
    if (line && line.length + word.length + 1 > max) {
      lines.push(line);
      line = word;
    } else line = line ? `${line} ${word}` : word;
  }
  if (line) lines.push(line);
  return lines;
}

const SENTENCES = [
  'We measure the line shapes of the sample at eleven temperatures and compare them with a model that has two free parameters.',
  'The agreement is better than two percent over the whole range, which is the first direct evidence for the proposed mechanism.',
  'Earlier work assumed that the width does not depend on the field, and this assumption is correct only near the center.',
  'A simple argument shows why the remaining difference grows with the square of the distance from the axis.',
  'We repeat the analysis with an independent data set and find the same slope inside the statistical error.',
  'The method needs no calibration source, so it is useful for instruments that cannot be opened after launch.',
  'Let the spectrum of the source be smooth on the scale of one channel; then the sum can be replaced by an integral.',
  'The code and the reduced data are public, and every figure can be made again with one command.',
];
const HEADINGS = ['Introduction', 'Method', 'Data', 'Results', 'Discussion', 'Conclusion'];

export function makePdf({ title = 'A small test paper', authors = 'Ada Example, Emmy Sample', pages = 6, outline = true }: PdfOptions = {}): Uint8Array<ArrayBuffer> {
  const objects: string[] = [];
  const add = (body: string) => objects.push(body);
  const FIRST = 10; // Objects before the pages.
  const pageId = (i: number) => FIRST + i * 2;

  // 1 catalog, 2 page tree, 3 to 5 fonts, 6 outline root, 7 info, 8 and 9 not used here.
  add(`<< /Type /Catalog /Pages 2 0 R /PageMode /UseNone${outline ? ' /Outlines 6 0 R' : ''} /OpenAction << /S /JavaScript /JS (app.alert\\("no"\\)) >> >>`);
  add(`<< /Type /Pages /Count ${pages} /Kids [${Array.from({ length: pages }, (_, i) => `${pageId(i)} 0 R`).join(' ')}] >>`);
  add('<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>');
  add('<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold /Encoding /WinAnsiEncoding >>');
  add('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>');
  const entries = outline ? pages : 0;
  const outlineId = (i: number) => FIRST + pages * 2 + i;
  add(entries ? `<< /Type /Outlines /Count ${entries} /First ${outlineId(0)} 0 R /Last ${outlineId(entries - 1)} 0 R >>` : '<< /Type /Outlines /Count 0 >>');
  add(`<< /Title (${escape(title)}) >>`);
  add('null');
  add('null');

  let sentence = 0;
  for (let i = 0; i < pages; i += 1) {
    const out: string[] = [];
    const text = (font: string, size: number, x: number, y: number, value: string) => out.push(`BT /${font} ${size} Tf ${x} ${y} Td (${escape(value)}) Tj ET`);
    let top = 720;
    if (i === 0) {
      for (const line of wrap(title, 19, 440)) {
        text('B', 19, 72, top, line);
        top -= 24;
      }
      text('R', 11, 72, top - 4, authors);
      top -= 30;
      text('B', 10, 72, top, 'Abstract');
      top -= 14;
      for (const line of wrap(SENTENCES.slice(0, 4).join(' '), 10, 460)) {
        text('R', 10, 72, top, line);
        top -= 13;
      }
      top -= 14;
    }
    for (const x of [72, 318]) {
      let y = top;
      if (x === 72) {
        text('B', 12, x, y, `${i + 1}  ${HEADINGS[i % HEADINGS.length]}`);
        y -= 18;
      } else if (i % 2 === 1) {
        // A figure: a line spectrum.
        out.push('0.6 w', `318 ${y - 118} 222 120 re S`);
        for (let k = 0; k < 24; k += 1) out.push(`${0.5 + (k % 3) * 0.7} w ${326 + k * 9} ${y - 114} m ${326 + k * 9} ${y - 110 + ((k * 37) % 100)} l S`);
        text('R', 9, 318, y - 132, `Figure ${i}. Lines of the sample at the lowest temperature.`);
        y -= 156;
      }
      while (y > 130) {
        const paragraph = Array.from({ length: 3 }, () => SENTENCES[sentence++ % SENTENCES.length]).join(' ');
        for (const line of wrap(paragraph, 10, 222)) {
          if (y < 84) break;
          text('R', 10, x, y, line);
          y -= 12.5;
        }
        y -= 8;
      }
    }
    const annotations: string[] = [];
    const link = (y: number, action: string) => annotations.push(`<< /Type /Annot /Subtype /Link /Rect [72 ${y - 3} 300 ${y + 10}] /Border [0 0 0] ${action} >>`);
    if (i === 0) {
      text('H', 8, 72, 64, 'Code: https://example.org/code');
      link(64, '/A << /S /URI /URI (https://example.org/code) >>');
      text('H', 8, 72, 50, 'Mail to the author');
      link(50, '/A << /S /URI /URI (mailto:author@example.org) >>');
      text('H', 8, 72, 36, `See section ${pages}`);
      link(36, `/Dest [${pageId(pages - 1)} 0 R /XYZ 0 760 0]`);
      annotations.push('<< /Type /Annot /Subtype /Link /Rect [320 30 540 44] /A << /S /JavaScript /JS (app.launchURL\\("https://example.org"\\)) >> >>');
    }
    text('H', 9, 300, 24, String(i + 1));
    const stream = out.join('\n');
    add(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /R 3 0 R /B 4 0 R /H 5 0 R >> >> /Contents ${pageId(i) + 1} 0 R${annotations.length ? ` /Annots [${annotations.join(' ')}]` : ''} >>`);
    add(`<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`);
  }
  for (let i = 0; i < entries; i += 1) {
    add(`<< /Title (${i + 1} ${HEADINGS[i % HEADINGS.length]}) /Parent 6 0 R /Dest [${pageId(i)} 0 R /XYZ 0 760 0]${i ? ` /Prev ${outlineId(i - 1)} 0 R` : ''}${i < entries - 1 ? ` /Next ${outlineId(i + 1)} 0 R` : ''} >>`);
  }

  let file = '%PDF-1.5\n';
  const offsets = objects.map((body, i) => {
    const at = file.length;
    file += `${i + 1} 0 obj\n${body}\nendobj\n`;
    return at;
  });
  const start = file.length;
  file += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${offsets.map((at) => `${String(at).padStart(10, '0')} 00000 n \n`).join('')}`;
  file += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R /Info 7 0 R >>\nstartxref\n${start}\n%%EOF\n`;
  return Uint8Array.from(file, (c) => c.charCodeAt(0));
}
