; Scheduling fixture for game-maker verify. B requests the overlapping route.
.p816
.smart
.include "hw.inc"

TRACE = $1400            ; one byte per VBlank interval: bit 0 map, bit 1 kernel
PRODUCT = $1402
DONE = $1404

.segment "CODE"
.proc reset
    sei
    clc
    xce
    cld
    rep #$10
    sep #$20
    .i16
    .a8
    ldx #$01ff
    txs
    stz a:$4200
    lda #$8f
    sta a:INIDISP
    stz a:TRACE
    stz a:TRACE+1
    stz a:DONE

    ldx #0
    jsr next_vblank
    jsr map_update
    jsr next_vblank
    inx
    lda #1
    sta a:BGMODE
    lda a:TRACE,x
    ora #2
    sta a:TRACE,x
    ; One signed inference MAC, starting at zero: -7 times 9.
    lda #$f9
    sta a:M7A
    lda #$ff
    sta a:M7A
    lda #9
    sta a:M7B
    ; Read the first serial pad bit (B). An ordinary cold boot leaves it up.
    lda #1
    sta a:$4016
    stz a:$4016
    lda a:$4016
    and #1
    beq @result
    jsr map_update
@result:
    rep #$20
    .a16
    lda a:MPYL
    sta a:PRODUCT
    sep #$20
    .a8
    lda #$5a
    sta a:DONE
    stp
.endproc

.proc next_vblank
    .a8
@active:
    lda a:$4212
    bmi @active
@blank:
    lda a:$4212
    bpl @blank
    rts
.endproc

.proc map_update
    .a8
    lda #7
    sta a:BGMODE
    ; Identity matrix for the map. Writing its A/B coefficients also changes
    ; the signed multiplier's operands, even with the display forced blank.
    stz a:M7A
    lda #1
    sta a:M7A
    stz a:M7B
    stz a:M7B
    stz a:M7C
    stz a:M7C
    stz a:M7D
    sta a:M7D
    lda a:TRACE,x
    ora #1
    sta a:TRACE,x
    rts
.endproc

rti_stub: rti
.byte "TOKENS4SNES-M7-SCHEDULE",0
.segment "HEADER"
.byte "MODE SEVEN SCHEDULER "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
