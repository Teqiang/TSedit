.686
.model flat
option casemap:none

EXTRN _tsedit_x86_GetSystemTimePreciseAsFileTime@0:PROC
EXTRN _tsedit_x86_ProcessPrng@0:PROC
EXTRN _tsedit_x86_WaitOnAddress@0:PROC
EXTRN _tsedit_x86_WakeByAddressSingle@0:PROC
EXTRN _tsedit_x86_WakeByAddressAll@0:PROC
EXTRN _tsedit_x86_CoTaskMemFree@0:PROC

PUBLIC __imp__GetSystemTimePreciseAsFileTime@4
PUBLIC __imp__ProcessPrng@8
PUBLIC __imp__WaitOnAddress@16
PUBLIC __imp__WakeByAddressSingle@4
PUBLIC __imp__WakeByAddressAll@4
PUBLIC __imp__CoTaskMemFree@4

.const
__imp__GetSystemTimePreciseAsFileTime@4 DD _tsedit_x86_GetSystemTimePreciseAsFileTime@0
__imp__ProcessPrng@8                     DD _tsedit_x86_ProcessPrng@0
__imp__WaitOnAddress@16                  DD _tsedit_x86_WaitOnAddress@0
__imp__WakeByAddressSingle@4             DD _tsedit_x86_WakeByAddressSingle@0
__imp__WakeByAddressAll@4                DD _tsedit_x86_WakeByAddressAll@0
__imp__CoTaskMemFree@4                   DD _tsedit_x86_CoTaskMemFree@0

END
