; Stock S-CPU and S-PPU registers used by Tokens4SNES.
; Names follow the SNESdev register map. Each line is the address only.
; The multiply latch rule lives in docs/optimization.md and docs/decisions.md D3.
; The shared old latch is $210D-$210E and $211B-$2120. A latch-chain kernel
; needs that range left alone for the whole matrix.

INIDISP  = $2100
OBJSEL   = $2101
OAMADDL  = $2102
OAMADDH  = $2103
BGMODE   = $2105
MOSAIC   = $2106
BG1SC    = $2107
BG2SC    = $2108
BG3SC    = $2109
BG4SC    = $210A
BG12NBA  = $210B
BG34NBA  = $210C
BG1HOFS  = $210D
BG1VOFS  = $210E
BG2HOFS  = $210F
BG2VOFS  = $2110
BG3HOFS  = $2111
BG3VOFS  = $2112
BG4HOFS  = $2113
BG4VOFS  = $2114
VMAIN    = $2115
VMADD    = $2116
VMDATAL  = $2118
M7SEL    = $211A
M7A      = $211B
M7B      = $211C
M7C      = $211D
M7D      = $211E
M7X      = $211F
M7Y      = $2120
CGADD    = $2121
CGDATA   = $2122
W12SEL   = $2123
W34SEL   = $2124
WOBJSEL  = $2125
WH0      = $2126
WH1      = $2127
WH2      = $2128
WH3      = $2129
WBGLOG   = $212A
WOBJLOG  = $212B
TM       = $212C
TS       = $212D
TMW      = $212E
TSW      = $212F
CGWSEL   = $2130
CGADSUB  = $2131
COLDATA  = $2132
SETINI   = $2133
MPYL     = $2134
MPYM     = $2135
MPYH     = $2136
; A read of SLHV latches OPHCT and OPVCT. Read each counter twice.
SLHV     = $2137
OPHCT    = $213C
OPVCT    = $213D
NMITIMEN = $4200
WRIO     = $4201
HDMAEN   = $420C
MEMSEL   = $420D
