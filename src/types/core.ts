export interface PharmacyProfile {
  id: string;
  name: string;
  ownerName: string | null;
  phone: string | null;
  address: string | null;
  licenseNo: string | null;
  currencyCode: string;
  currencySymbol: string;
  timezone: string;
  inactivityLockMinutes: number;
}

export interface SystemHealth {
  integrityOk: boolean;
  integrityMessage: string;
  schemaVersion: number;
  dbSizeBytes: number;
  dbPath: string;
}

export interface SessionUser {
  userId: string;
  branchId: string;
  username: string;
  fullName: string;
  roles: string[];
  permissions: string[];
  isLocked: boolean;
  loggedInAt: string;
}

export interface BootstrapState {
  needsSetup: boolean;
  pharmacy: PharmacyProfile | null;
  session: SessionUser | null;
  health: SystemHealth;
}

export interface InitializeSetupInput {
  pharmacyName: string;
  ownerName: string;
  pharmacyPhone?: string;
  pharmacyAddress?: string;
  licenseNo?: string;
  currencyCode?: string;
  currencySymbol?: string;
  timezone?: string;
  adminFullName: string;
  adminUsername: string;
  adminPassword: string;
}

export interface LoginInput {
  username: string;
  password: string;
}

export interface ApiErrorPayload {
  code: string;
  message: string;
}

export type NavSectionId =
  | "dashboard"
  | "pos"
  | "medicines"
  | "inventory"
  | "purchases"
  | "customers"
  | "suppliers"
  | "expiry"
  | "accounting"
  | "prescriptions"
  | "employees"
  | "reports"
  | "settings"
  | "backup_audit";
