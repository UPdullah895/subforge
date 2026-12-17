export interface MuxCompressOptions {
  enabled: boolean;
  encoder: "h264" | "h265" | "av1" | "av2";
  crf: number;
  preset: string;
  threads: number;
  useGpu: boolean;
  cpuPercent: number;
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
  hearingImpaired: boolean;
  visualImpaired: boolean;
  commentary: boolean;
  originalLanguage: boolean;
  textDescriptions: boolean;
}

export interface MuxStartPayload {
  outputPath: string;
  videoStream: number | null;
  keepAttachments: boolean;
  splitMinutes: number | null;
  startPaused: boolean;
  metadataOnly: boolean;
  idleMode: boolean;
  tracks: MuxTrackSpec[];
  compress: MuxCompressOptions;
}
