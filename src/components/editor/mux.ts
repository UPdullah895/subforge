export interface MuxCompressOptions {
  enabled: boolean;
  encoder: "h264" | "h265";
  crf: number;
  preset: string;
  threads: number;
}

export interface MuxTrackSpec {
  key: string;
  source: "embedded" | "current";
  kind: "audio" | "subtitle";
  index: number | null;
  codec: string;
  enabled: boolean;
  language: string;
  name: string;
  default: boolean;
  forced: boolean;
}

export interface MuxStartPayload {
  outputPath: string;
  videoStream: number | null;
  tracks: MuxTrackSpec[];
  compress: MuxCompressOptions;
}
