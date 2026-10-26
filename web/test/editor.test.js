import { test } from 'node:test';
import assert from 'node:assert/strict';
import { byteOffset, caretOffset, textareaByteOffset } from '../src/editor.js';

test('textarea carets and source bytes round trip across Unicode and CRLF', () => {
  const text = 'é\r\nlet 𐐀 = "🦀"\n';
  let caret = 0;
  for (const character of text) {
    assert.equal(caretOffset(text, byteOffset(text, caret)), caret);
    caret += character.length;
  }
  assert.equal(caretOffset(text, byteOffset(text, text.length)), text.length);
  assert.equal(byteOffset(text, text.indexOf('𐐀')), Buffer.byteLength('é\r\nlet '));
});

test('positions reject split surrogates, split UTF-8, and out of bounds', () => {
  const text = 'a𐐀z';
  assert.throws(() => byteOffset(text, 2), /splits a Unicode/);
  for (const position of [-1, 5, 1.5, NaN]) assert.throws(() => byteOffset(text, position));
  for (const position of [-1, 2, 3, 4, 7, 1.5, NaN])
    assert.throws(() => caretOffset(text, position));
  assert.equal(caretOffset(text, 5), 3);
  assert.equal(byteOffset('', 0), 0);
  assert.equal(caretOffset('', 0), 0);
});

test('textarea positions account for preserved CRLF source bytes', () => {
  const text = 'é\r\nlet 𐐀 = "🦀"\r\n';
  const visible = text.replaceAll('\r\n', '\n');
  assert.equal(textareaByteOffset(text, visible.indexOf('𐐀')), Buffer.byteLength('é\r\nlet '));
  assert.equal(textareaByteOffset(text, visible.length), Buffer.byteLength(text));
  assert.throws(() => textareaByteOffset(text, visible.indexOf('𐐀') + 1), /splits a Unicode/);
});
