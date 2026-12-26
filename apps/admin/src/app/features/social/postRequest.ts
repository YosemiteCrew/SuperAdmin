import type { PostMode } from './limits';
import type { InstagramPostOptions, TikTokPostOptions } from './types';

export { checkVideo, parsePostForm, parseReelForm } from '@/app/lib/native';
export { MAX_CAPTION_LENGTH } from './limits';

/** The subset of File this parser uses, so tests need no DOM File implementation. */
export interface UploadedVideo {
  size: number;
  type: string;
  arrayBuffer: () => Promise<ArrayBuffer>;
}

export interface ParsedPost {
  video: UploadedVideo;
  mode: PostMode;
  options: TikTokPostOptions;
}

export interface ParseFailure {
  message: string;
  status: number;
}

export interface ParsedReel {
  // Exactly one is set. `videoUrl` is a public HTTPS URL Instagram fetches
  // server-side (the only Reels path Instagram Login supports); `video` is an
  // uploaded file for the resumable composer path.
  video?: UploadedVideo;
  videoUrl?: string;
  options: InstagramPostOptions;
}
