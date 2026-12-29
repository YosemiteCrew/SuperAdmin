/**
 * @jest-environment node
 */

import {
  MAX_CAPTION_LENGTH,
  MAX_TITLE_LENGTH,
  MAX_VIDEO_BYTES,
} from '@/app/features/social/limits';
import { checkVideo, parsePostForm, parseReelForm } from '@/app/features/social/postRequest';

it('retains the original upload and uses the first supplied value without reading the video', () => {
  const form = new FormData();
  const upload = new File(['clip'], 'example.mp4', { type: 'video/mp4' });
  form.append('video', upload);
  form.append('title', '  Title  ');
  form.append('mode', 'unknown');
  form.append('mode', 'direct');
  form.append('caption', '  Caption  ');
  const read = jest.spyOn(upload, 'arrayBuffer');
  expect(checkVideo(upload)).toBe(upload);
  const post = parsePostForm(form);
  const reel = parseReelForm(form);
  if ('message' in post || 'message' in reel)
    throw new Error('Expected both forms to accept the upload');
  expect(post.video).toBe(upload);
  expect(reel.video).toBe(upload);
  expect(post.mode).toBe('draft');
  expect(post.options).toMatchObject({ title: 'Title', privacy: 'SELF_ONLY' });
  expect(reel.options).toEqual({ caption: 'Caption', shareToFeed: true });
  expect(read).not.toHaveBeenCalled();
});

it('matches the composer limits and rejects a file without a usable reader', () => {
  const clip = { size: MAX_VIDEO_BYTES, type: 'video/mp4', arrayBuffer: jest.fn() };
  expect(checkVideo(clip)).toBe(clip);
  expect(checkVideo({ ...clip, size: MAX_VIDEO_BYTES + 1 })).toMatchObject({ status: 413 });
  expect(checkVideo({ ...clip, arrayBuffer: null })).toMatchObject({ status: 400 });
  const form = new FormData();
  form.set('video', new File(['x'], 'video.mp4'));
  for (const [name, limit, parse] of [
    ['title', MAX_TITLE_LENGTH, parsePostForm],
    ['caption', MAX_CAPTION_LENGTH, parseReelForm],
  ] as const) {
    const value = '🐾'.repeat(limit / 2);
    form.set(name, value);
    expect(parse(form)).not.toHaveProperty('message');
    form.set(name, value + 'a');
    expect(parse(form)).toMatchObject({ status: 400 });
  }
});
