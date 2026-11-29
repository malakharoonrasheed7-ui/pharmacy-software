export interface DetectedPrinter {
  name: string;
  portOrUri: string | null;
  kind: "THERMAL" | "USB_RAW" | "STANDARD" | string;
  isDefault: boolean;
  status: string;
}

export interface DetectedScanner {
  name: string;
  devicePath: string;
  connectionType: "USB_HID" | "USB_SERIAL" | string;
  isLikelyScanner: boolean;
}

export interface HardwareDetection {
  platform: string;
  printers: DetectedPrinter[];
  scanners: DetectedScanner[];
  hidKeyboardWedgeReady: boolean;
  checkedAt: string;
}
