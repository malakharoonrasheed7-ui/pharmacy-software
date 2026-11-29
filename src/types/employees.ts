export interface RoleOption {
  id: string;
  code: string;
  name: string;
  description: string | null;
}

export interface BranchOption {
  id: string;
  code: string;
  name: string;
}

export interface EmployeeRecord {
  id: string;
  username: string;
  fullName: string;
  phone: string | null;
  branchId: string;
  branchName: string;
  roleId: string;
  roleCode: string;
  roleName: string;
  isActive: boolean;
  failedLoginCount: number;
  lockedUntil: string | null;
  lastLoginAt: string | null;
  createdAt: string;
}

export interface EmployeesDirectory {
  employees: EmployeeRecord[];
  roles: RoleOption[];
  branches: BranchOption[];
}

export interface UpsertEmployeeInput {
  id?: string;
  username: string;
  fullName: string;
  phone?: string;
  branchId?: string;
  roleId: string;
  password?: string;
  isActive?: boolean;
}
