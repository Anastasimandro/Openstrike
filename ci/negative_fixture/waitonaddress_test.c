/* Negative fixture for Windows 7 import table gate
 * This program imports WaitOnAddress (Windows 8+ API) and should be rejected by check_win7_imports.sh
 * Copyright (c) 2026 OpenStrike Project
 * waitonaddress_test.c is part of OpenStrike.
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

#include <windows.h>
#include <synchapi.h>

int main(void) {
    // This call imports WaitOnAddress from api-ms-win-core-synch-l1-2-0.dll
    // which is only available on Windows 8+
    // The import table gate must detect this and fail.
    volatile int address = 0;
    WaitOnAddress(&address, NULL, sizeof(int), 0);
    return 0;
}
