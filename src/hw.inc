; Stock S-CPU and S-PPU registers used by 5a22lm.
; Names follow the SNESdev register map. Each line is the address only.
; The multiply latch rule lives in docs/optimization.md and docs/decisions.md D3.
; The shared old latch is $210D-$210E and $211B-$2120. A latch-chain kernel
; needs that range left alone for the whole matrix.

INIDISP = $2100
BGMODE  = $2105
BG1SC   = $2107
BG12NBA = $210B
BG1HOFS = $210D
BG1VOFS = $210E
VMADD   = $2116
VMDATAL = $2118
M7A     = $211B
M7B     = $211C
CGADD   = $2121
CGDATA  = $2122
TM      = $212C
TS      = $212D
MPYL    = $2134
MPYM    = $2135
MPYH    = $2136
NMITIMEN = $4200
MEMSEL  = $420D
