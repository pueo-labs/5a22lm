; A real NTSC VBlank between the two writes that assemble M7A.
; The receiver is the same handler used by the stock terminal.
.p816
.smart
.include "hw.inc"
.segment "CODE"

.ifdef NIGHT_ENTRY
.include "night_beam.inc"
.include "night_flash_steps.inc"
.endif
.include "terminal_nmi.inc"

; The controls alter one observable while leaving the hardware interrupt
; frame intact. The normal build vectors directly to the terminal handler.
.ifdef BREAK_LATCH
.proc bad_nmi
    php
    sep #$20
    .a8
    stz a:$211b
    plp
    jmp terminal_nmi
.endproc
.elseif .defined(BREAK_BANK)
.proc bad_nmi
    phk
    plb
    jmp terminal_nmi
.endproc
.endif

; Each 16-byte record holds the returned A, X, Y, D, DBR, P, stack pointer,
; handler release byte and signed 24-bit product. Pulsing the NMI between
; the two operand writes deliberately stretches an otherwise short window.
.macro sample slot, widths, direct, low, high, factor
.local visible
    rep #$30
    .a16
    .i16
    lda #direct
    tcd
    sep #$20
    .a8
    lda #$81
    pha
    plb
visible:
    lda a:$4212
    bmi visible
.ifdef NIGHT_ENTRY
    ; A fresh Y edge in the first flash interval takes the deepest visual
    ; branch. The handler must preserve the interrupted index width.
    rep #$20
    .a16
    lda #0
    sta f:$7e3310
    sta f:$7e3312
    lda #2
    sta f:$7e33c6
    sep #$20
    .a8
.endif
    lda #$a5
    sta f:$7e3204
    lda #low
.if direct = $2100
    sta z:$1b
.else
    sta a:$211b
.endif
    rep #$30
    .a16
    .i16
    lda #$b681
    ldx #$3c7a
    ldy #$5bd6
    sep #widths
    sec
    wai
    php
    rep #$30
    .a16
    .i16
    sta f:$7e0400+slot
    txa
    sta f:$7e0402+slot
    tya
    sta f:$7e0404+slot
    phd
    pla
    sta f:$7e0406+slot
    sep #$20
    .a8
    phb
    pla
    sta f:$7e0408+slot
    pla
    sta f:$7e0409+slot
    tsx
    rep #$20
    .a16
    txa
    sta f:$7e040a+slot
    sep #$20
    .a8
.ifdef NIGHT_ENTRY
    lda f:$7e33c6
.else
    lda f:$7e3204
.endif
    sta f:$7e040c+slot
    lda #high
.if direct = $2100
    sta z:$1b
    lda #factor
    sta z:$1c
    lda z:$34
    sta f:$7e040d+slot
    rep #$20
    .a16
    lda z:$35
.else
    sta a:$211b
    lda #factor
    sta a:$211c
    lda a:$2134
    sta f:$7e040d+slot
    rep #$20
    .a16
    lda a:$2135
.endif
    sta f:$7e040e+slot
.endmacro

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    lda #0
    tcd
    phk
    plb
    sep #$20
    .a8
    stz a:$0010
    stz NMITIMEN
    stz HDMAEN
    ldx #$0100
    lda #$a5
@stack:
    sta a:$0000,x
    inx
    cpx #$0200
    bne @stack
    lda #$80
    sta INIDISP
    stz SETINI
    lda #1
    sta BGMODE
    stz TM
    stz TS
    stz CGWSEL
    stz CGADSUB
    stz CGADD
    lda #$c2
    sta CGDATA
    lda #$38
    sta CGDATA
    lda #15
    sta INIDISP
    lda a:$4210
    lda #$81
    sta NMITIMEN
    sample  0, $00, $2100, $80, $ff, $80
    sample 16, $10, $0000, $7f, $00, $7f
    sample 32, $20, $2100, $80, $ff, $7f
    sample 48, $30, $0000, $7f, $00, $80
    sep #$20
    .a8
    stz NMITIMEN
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc
rti_stub: rti
.byte "TOKENS4SNES-MAC-NMI",0
.segment "HEADER"
.byte "MATRIX VBLANK PROBE  "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub
.if .defined(BREAK_LATCH) .or .defined(BREAK_BANK)
.word bad_nmi
.else
.word terminal_nmi
.endif
.word 0,rti_stub,0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
