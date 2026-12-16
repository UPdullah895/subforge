export interface MuxCompressOptions {
  enabled: boolean;
  encoder: "h264" | "h265";
  crf: number;
  preset: string;
  threads: number;
}

export interface MuxStartPayload {
  outputPath: string;
  videoStream: number | null;
  audioStreams: number[];
  subtitleStreams: number[];
  compress: MuxCompressOptions;
}
