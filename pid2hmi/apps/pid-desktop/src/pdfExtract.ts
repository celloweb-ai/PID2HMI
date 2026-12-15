import * as pdfjsLib from "pdfjs-dist";
import type {
  ExternalPdfPageInput,
  ExternalPdfWordInput,
  PdfOcrTileInput,
} from "./types";

interface PdfJsTextItemLike {
  str?: string;
  transform?: number[];
  width?: number;
  height?: number;
}

interface PdfJsAnnotationLike {
  rect?: number[];
  contents?: string;
  contentsObj?: { str?: string };
}

export interface PdfJsExtractResult {
  pages: ExternalPdfPageInput[];
  totalPages: number;
  truncatedPages: number;
}

/**
 * Extrai todas as palavras (texto vetorial + anotações AutoCAD SHX `/Annots`) de um PDF via
 * `pdfjs-dist` já com todas as transformações de página (`/Rotate`, `CropBox`, `CTM`,
 * `Form XObject`, `ToUnicode CMap`) resolvidas para coordenadas topo-esquerda em pontos PDF.
 */
export async function extractPdfJsPages(
  pdfDoc: pdfjsLib.PDFDocumentProxy,
  maxPages = 30,
  shouldCancel?: () => boolean
): Promise<PdfJsExtractResult> {
  const limit = Math.min(pdfDoc.numPages, maxPages);
  const pages: ExternalPdfPageInput[] = [];

  for (let pageNo = 1; pageNo <= limit; pageNo++) {
    if (shouldCancel?.()) break;
    const page = await pdfDoc.getPage(pageNo);
    const viewport = page.getViewport({ scale: 1 });
    const pageW = Math.max(1, viewport.width);
    const pageH = Math.max(1, viewport.height);
    const words: ExternalPdfWordInput[] = [];

    // 1. Camada de texto (inclui Form XObjects, CID/Identity-H, Type3 e CTM rotacionado 0°/90°/180°/270°)
    try {
      const content = await page.getTextContent();
      for (const rawItem of content.items) {
        const item = rawItem as PdfJsTextItemLike;
        const rawStr = typeof item.str === "string" ? item.str.trim() : "";
        if (!rawStr || !Array.isArray(item.transform) || item.transform.length < 6) {
          continue;
        }
        const tx = pdfjsLib.Util.transform(viewport.transform, item.transform);
        const fontHeight = Math.max(
          2,
          Math.hypot(tx[2], tx[3]) || Math.abs(item.height ?? 0) || 8
        );
        const rotated = Math.abs(tx[1]) > Math.abs(tx[0]) * 1.15;
        const goingLeft = !rotated && tx[0] < 0;
        const advanceW = Math.max(
          Math.abs(item.width ?? 0) * (viewport.scale || 1),
          rawStr.length * fontHeight * 0.45
        );

        let x0: number;
        let y0: number;
        let x1: number;
        let y1: number;

        let goingUp = false;
        if (rotated) {
          // Texto vertical (90° CCW: tx[1] < 0, ascender para esquerda; 90° CW: tx[1] > 0, ascender para direita)
          goingUp = tx[1] < 0;
          if (goingUp) {
            x0 = Math.max(0, tx[4] - fontHeight * 0.85);
            x1 = Math.min(pageW, tx[4] + fontHeight * 0.35);
            y1 = Math.min(pageH, tx[5]);
            y0 = Math.max(0, tx[5] - advanceW);
          } else {
            x0 = Math.max(0, tx[4] - fontHeight * 0.35);
            x1 = Math.min(pageW, tx[4] + fontHeight * 0.85);
            y0 = Math.max(0, tx[5]);
            y1 = Math.min(pageH, tx[5] + advanceW);
          }
          if (x1 <= x0) x1 = Math.min(pageW, x0 + fontHeight);
          if (y1 <= y0) y1 = Math.min(pageH, y0 + fontHeight);
        } else if (goingLeft) {
          // Texto horizontal invertido 180° (avança para a esquerda, ascender para baixo)
          x1 = Math.min(pageW, Math.max(0, tx[4]));
          x0 = Math.max(0, x1 - advanceW);
          y0 = Math.max(0, tx[5] - fontHeight * 0.2);
          y1 = Math.min(pageH, y0 + fontHeight * 1.05);
          if (x1 <= x0) x1 = Math.min(pageW, x0 + fontHeight * 0.5);
          if (y1 <= y0) y1 = Math.min(pageH, y0 + fontHeight);
        } else {
          x0 = Math.max(0, tx[4]);
          x1 = Math.min(pageW, x0 + advanceW);
          y1 = Math.min(pageH, tx[5] + fontHeight * 0.2);
          y0 = Math.max(0, y1 - fontHeight * 1.05);
          if (x1 <= x0) x1 = Math.min(pageW, x0 + fontHeight * 0.5);
          if (y1 <= y0) y1 = Math.min(pageH, y0 + fontHeight);
        }

        const tokens = rawStr.split(/\s+/).filter(Boolean);
        if (tokens.length <= 1) {
          words.push({ text: rawStr, bbox: [x0, y0, x1, y1], rotated });
          continue;
        }

        const totalChars = Math.max(1, rawStr.length);
        let searchFrom = 0;
        for (const tok of tokens) {
          const foundAt = rawStr.indexOf(tok, searchFrom);
          const startIdx = foundAt >= 0 ? foundAt : searchFrom;
          const startF = startIdx / totalChars;
          const endF = Math.min(1, (startIdx + tok.length) / totalChars);
          if (rotated) {
            const spanH = Math.max(1, y1 - y0);
            if (goingUp) {
              // 90° CCW (leitura de baixo para cima): primeiro token fica próximo a y1
              const ty1 = y1 - spanH * startF;
              const ty0 = Math.max(y0, Math.min(ty1 - 1, y1 - spanH * endF));
              words.push({ text: tok, bbox: [x0, ty0, x1, ty1], rotated: true });
            } else {
              // 90° CW (leitura de cima para baixo): primeiro token fica próximo a y0
              const ty0 = y0 + spanH * startF;
              const ty1 = Math.max(ty0 + 1, y0 + spanH * endF);
              words.push({ text: tok, bbox: [x0, ty0, x1, ty1], rotated: true });
            }
          } else if (goingLeft) {
            const spanW = Math.max(1, x1 - x0);
            const tx1 = x1 - spanW * startF;
            const tx0 = Math.max(x0, Math.min(tx1 - 1, x1 - spanW * endF));
            words.push({ text: tok, bbox: [tx0, y0, tx1, y1], rotated: false });
          } else {
            const spanW = Math.max(1, x1 - x0);
            const tx0 = x0 + spanW * startF;
            const tx1 = Math.max(tx0 + 1, x0 + spanW * endF);
            words.push({ text: tok, bbox: [tx0, y0, tx1, y1], rotated: false });
          }
          searchFrom = startIdx + tok.length;
        }
      }
    } catch {
      // Continua para anotações mesmo se getTextContent falhar em alguma página
    }

    // 2. Anotações PDF (`/Annots`, incluindo comentários `AutoCAD SHX Text` com refs indiretas)
    try {
      const annots = (await page.getAnnotations()) as PdfJsAnnotationLike[];
      for (const annot of annots) {
        const text = (annot.contentsObj?.str ?? annot.contents ?? "").trim();
        const upper = text.toUpperCase();
        const isNarrativeNote =
          upper.startsWith("NOTES:") ||
          upper.startsWith("NOTE:") ||
          upper.startsWith("GENERAL NOTES") ||
          upper.startsWith("HOLDS:") ||
          upper.startsWith("HOLD:") ||
          upper.startsWith("LEGEND:") ||
          upper.startsWith("REVISION DESCRIPTION") ||
          upper.includes(".DWG") ||
          upper.includes("REFER VENDOR DOCUMENT") ||
          upper.includes("REFERENCE DRAWING") ||
          (text.length >= 160 && (text.includes(". ") || text.includes("; ")));
        if (
          !text ||
          isNarrativeNote ||
          text.startsWith("http://") ||
          text.startsWith("https://") ||
          text.startsWith("mailto:") ||
          !Array.isArray(annot.rect) ||
          annot.rect.length < 4
        ) {
          continue;
        }
        const [m0, m1, m2, m3, m4, m5] = viewport.transform;
        const p0x = m0 * annot.rect[0] + m2 * annot.rect[1] + m4;
        const p0y = m1 * annot.rect[0] + m3 * annot.rect[1] + m5;
        const p1x = m0 * annot.rect[2] + m2 * annot.rect[3] + m4;
        const p1y = m1 * annot.rect[2] + m3 * annot.rect[3] + m5;
        const ax0 = Math.max(0, Math.min(p0x, p1x));
        const ax1 = Math.min(pageW, Math.max(p0x, p1x));
        const ay0 = Math.max(0, Math.min(p0y, p1y));
        const ay1 = Math.min(pageH, Math.max(p0y, p1y));
        const lines = text
          .split(/\r?\n/)
          .map((l) => l.trim())
          .filter(Boolean);
        if (lines.length === 0) continue;

        const boxH = Math.max(ay1 - ay0, lines.length * 6);
        const boxW = Math.max(ax1 - ax0, 4);
        const isVerticalAnnot = lines.length === 1 && boxH > boxW * 1.8 && boxW <= 24;

        if (!isVerticalAnnot && lines.length === 1 && boxH > 28 && boxW > 24) {
          const parts = lines[0].split(/\s+/).filter(Boolean);
          if (parts.length >= 2) {
            const totalChars = Math.max(1, lines[0].length);
            const estRowH = Math.min(18, Math.max(8, Math.sqrt(((boxW * boxH) / totalChars) * 2.1)));
            const estRows = Math.min(12, Math.max(2, Math.round(boxH / estRowH)));
            const rowH = Math.min(22, Math.max(6, boxH / estRows));
            const charsPerRow = Math.max(6, totalChars / estRows);
            let rowIdx = 0;
            let colChars = 0;
            for (const tok of parts) {
              if (colChars > 0 && colChars + tok.length > charsPerRow * 1.15 && rowIdx + 1 < estRows) {
                rowIdx += 1;
                colChars = 0;
              }
              const sf = Math.min(0.95, colChars / charsPerRow);
              const ef = Math.min(1, (colChars + tok.length) / charsPerRow);
              const tx0 = Math.min(pageW, ax0 + boxW * sf);
              const tx1 = Math.min(pageW, Math.max(tx0 + 2, ax0 + boxW * ef));
              const ty0 = Math.min(pageH, ay0 + rowIdx * rowH);
              const ty1 = Math.min(pageH, ty0 + rowH);
              words.push({ text: tok, bbox: [tx0, ty0, tx1, ty1], rotated: false });
              colChars += tok.length + 1;
            }
            continue;
          }
        }

        const lineH = Math.max(4, boxH / lines.length);

        lines.forEach((line, li) => {
          const ly0 = Math.min(pageH, ay0 + li * lineH);
          const ly1 = Math.min(pageH, ly0 + lineH);
          const parts = line.split(/\s+/).filter(Boolean);
          if (parts.length <= 1) {
            words.push({
              text: parts[0] ?? line,
              bbox: [ax0, ly0, Math.min(pageW, ax0 + boxW), ly1],
              rotated: isVerticalAnnot,
            });
            return;
          }
          const total = Math.max(1, line.length);
          let searchFrom = 0;
          for (const tok of parts) {
            const foundAt = line.indexOf(tok, searchFrom);
            const cur = foundAt >= 0 ? foundAt : searchFrom;
            const sf = cur / total;
            const ef = Math.min(1, (cur + tok.length) / total);
            if (isVerticalAnnot) {
              const ty0 = Math.min(pageH, ay0 + boxH * sf);
              const ty1 = Math.min(pageH, Math.max(ty0 + 1, ay0 + boxH * ef));
              words.push({
                text: tok,
                bbox: [ax0, ty0, Math.min(pageW, ax0 + boxW), ty1],
                rotated: true,
              });
            } else {
              const tx0 = Math.min(pageW, ax0 + boxW * sf);
              const tx1 = Math.min(pageW, Math.max(tx0 + 1, ax0 + boxW * ef));
              words.push({ text: tok, bbox: [tx0, ly0, tx1, ly1], rotated: false });
            }
            searchFrom = cur + tok.length;
          }
        });
      }
    } catch {
      // Ignora falhas isoladas de anotação
    }

    page.cleanup();
    pages.push({ page: pageNo, width: pageW, height: pageH, words });
  }

  return {
    pages,
    totalPages: pdfDoc.numPages,
    truncatedPages: Math.max(0, pdfDoc.numPages - limit),
  };
}

/**
 * Renderiza páginas selecionadas de um PDF em uma grade de tiles PNG de alta resolução com
 * sobreposição (12%) para OCR nativo offline (`Windows.Media.Ocr` / `tesseract`), enviando
 * os tiles página a página via `onPageReady` (evitando estourar o limite IPC de 128 MiB) ou
 * retornando o vetor agregado caso nenhum callback de lote seja fornecido.
 */
export async function renderPdfPagesToOcrTiles(
  pdfDoc: pdfjsLib.PDFDocumentProxy,
  pageNumbers: number[],
  onProgress?: (done: number, total: number) => void,
  shouldCancel?: () => boolean,
  onPageReady?: (pageNo: number, pageTiles: PdfOcrTileInput[]) => Promise<void>
): Promise<PdfOcrTileInput[]> {
  const validPages = pageNumbers
    .filter((p) => p >= 1 && p <= pdfDoc.numPages)
    .slice(0, 6);
  if (validPages.length === 0) return [];

  // Planeja grade por página para saber o total de tiles de antemão
  const plans: Array<{
    pageNo: number;
    pageW: number;
    pageH: number;
    cols: number;
    rows: number;
    scale: number;
  }> = [];

  for (const pageNo of validPages) {
    if (shouldCancel?.()) return [];
    const page = await pdfDoc.getPage(pageNo);
    const vp1 = page.getViewport({ scale: 1 });
    const pageW = Math.max(1, vp1.width);
    const pageH = Math.max(1, vp1.height);
    page.cleanup();
    const longSide = Math.max(pageW, pageH);

    // Folhas A1/A0 (> 1600pt): 4×3 tiles a ~2.2× (~5200px efetivos);
    // Folhas A3/A4 (<= 1200pt): 2×2 ou 3×2 tiles a ~3.0× (~3600px efetivos).
    const cols = longSide >= 1600 ? 4 : longSide >= 1000 ? 3 : 2;
    const rows = pageH > pageW ? cols : Math.max(2, Math.round((cols * pageH) / pageW));
    const targetLongPx = longSide >= 1600 ? 5400 : 3600;
    const scale = Math.min(3.4, Math.max(1.8, targetLongPx / longSide));
    plans.push({ pageNo, pageW, pageH, cols, rows, scale });
  }

  const totalTiles = plans.reduce((acc, p) => acc + p.cols * p.rows, 0);
  let doneTiles = 0;
  const out: PdfOcrTileInput[] = [];
  const canvas = document.createElement("canvas");

  try {
    for (const plan of plans) {
      if (shouldCancel?.()) break;
      const page = await pdfDoc.getPage(plan.pageNo);
      const { pageW, pageH, cols, rows, scale } = plan;
      const stepX = pageW / cols;
      const stepY = pageH / rows;
      const ovX = stepX * 0.12;
      const ovY = stepY * 0.12;
      const pageTiles: PdfOcrTileInput[] = [];

      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          if (shouldCancel?.()) {
            page.cleanup();
            return out;
          }

          const rx0 = Math.max(0, c * stepX - (c > 0 ? ovX : 0));
          const ry0 = Math.max(0, r * stepY - (r > 0 ? ovY : 0));
          const rx1 = Math.min(pageW, (c + 1) * stepX + (c + 1 < cols ? ovX : 0));
          const ry1 = Math.min(pageH, (r + 1) * stepY + (r + 1 < rows ? ovY : 0));

          const spanX = Math.max(1, rx1 - rx0);
          const spanY = Math.max(1, ry1 - ry0);
          const effScale = Math.min(scale, 2400 / spanX, 2400 / spanY);
          const tileW = Math.max(64, Math.round(spanX * effScale));
          const tileH = Math.max(64, Math.round(spanY * effScale));

          canvas.width = tileW;
          canvas.height = tileH;
          const ctx = canvas.getContext("2d");
          if (!ctx) continue;

          ctx.fillStyle = "#ffffff";
          ctx.fillRect(0, 0, tileW, tileH);

          const baseVp = page.getViewport({
            scale: effScale,
            offsetX: -rx0 * effScale,
            offsetY: -ry0 * effScale,
          });

          const task = page.render({
            canvasContext: ctx,
            viewport: baseVp,
            canvas,
          });
          await task.promise;

          const dataUrl = canvas.toDataURL("image/png");
          const commaIdx = dataUrl.indexOf(",");
          const pngBase64 = commaIdx >= 0 ? dataUrl.slice(commaIdx + 1) : dataUrl;

          const tile: PdfOcrTileInput = {
            page: plan.pageNo,
            page_width: pageW,
            page_height: pageH,
            rect_pt: [
              rx0,
              ry0,
              Math.min(pageW, rx0 + tileW / effScale),
              Math.min(pageH, ry0 + tileH / effScale),
            ],
            png_base64: pngBase64,
          };
          pageTiles.push(tile);

          doneTiles += 1;
          onProgress?.(doneTiles, totalTiles);
        }
      }
      page.cleanup();

      if (pageTiles.length > 0) {
        if (onPageReady) {
          await onPageReady(plan.pageNo, pageTiles);
        } else {
          out.push(...pageTiles);
        }
      }
    }
  } finally {
    canvas.width = 0;
    canvas.height = 0;
  }

  return out;
}
