; Rescale after a textbook PPU dot product. No model and no bank map.
;
; Each row is at most 4 int8 weights times 4 int8 activations. The multiply
; is the textbook form: sign-extend the activation onto $211B, write the
; weight to $211C, add the low 16 bits at $2134. Direct page is $2100 only
; inside that loop. This does not choose the packed-ROM kernel. Design A
; and Design B stay open with the clock half of issue #22.
;
; The rescale is rescale_acc: m_comb = (m_x * m_w + 128) >> 8, then a
; round-half-up shift of e_x + e_w - 8 - out_q, then the sign, then clamp
; to i16. A zero mantissa or a zero dot is zero. Results are i16 words.
; The last word is the saturation count.

.p816
.smart
.include "hw.inc"

.segment "CODE"

.proc rti_stub
    rti
.endproc

.proc store16
    sep #$10
    .a16
    .i8
    ldx a:$0018
    sta a:$0400, x
    inx
    inx
    txa
    sep #$20
    .a8
    sta a:$0018
    rts
.endproc

.proc read_byte
    sep #$20
    .a8
    lda ($70)
    sta a:$003f
    rep #$20
    .a16
    inc a:$0070
    sep #$20
    .a8
    lda a:$003f
    rts
.endproc

.proc clear_acc
    rep #$20
    .a16
    .i8
    lda #$0000
    sep #$20
    .a8
    stz a:$0012
    stz a:$0013
    rep #$20
    .a16
    rts
.endproc

; Entered with A=16 and V set. Adjusts the high byte from the sign of A.
.proc fix24
    .a16
    .i8
    pha
    sep #$20
    .a8
    xba
    bmi @neg
    dec a:$0012
    bra @join
@neg:
    .a8
    inc a:$0012
@join:
    .a8
    inc a:$0013
    rep #$20
    .a16
    pla
    rts
.endproc

.proc mul_u16
    sep #$30
    .a8
    .i8
    rep #$20
    .a16
    lda #0
    sta a:$0024
    sta a:$0026
    lda a:$0020
    sta a:$0028
    lda #0
    sta a:$002a
    sep #$20
    .a8
    ldx #16
@bit:
    .a8
    .i8
    lda a:$0022
    and #1
    beq @noadd
    clc
    lda a:$0024
    adc a:$0028
    sta a:$0024
    lda a:$0025
    adc a:$0029
    sta a:$0025
    lda a:$0026
    adc a:$002a
    sta a:$0026
    lda a:$0027
    adc a:$002b
    sta a:$0027
@noadd:
    .a8
    .i8
    lda a:$0028
    asl a
    sta a:$0028
    lda a:$0029
    rol a
    sta a:$0029
    lda a:$002a
    rol a
    sta a:$002a
    lda a:$002b
    rol a
    sta a:$002b
    lda a:$0023
    lsr a
    sta a:$0023
    lda a:$0022
    ror a
    sta a:$0022
    dex
    bne @bit
    rts
.endproc

; Textbook dot. Weights at $0600, activations at $0610, length at $1C.
; Returns the low 16 bits in A and the high byte at $0012. D is 0 on exit.
.proc mac_row
    jsr clear_acc
    rep #$20
    .a16
    lda #$2100
    tcd
    sep #$20
    .a8
    stz a:$0016
    stz a:$0017
    rep #$20
    .a16
    lda #$0000
@mac:
    .a16
    pha
    sep #$20
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcc @body
    rep #$20
    .a16
    pla
    jmp @done
@body:
    .a8
    .i8
    lda a:$0016
    tax
    lda a:$0610, x
    tay
    sty z:$1B
    bmi @neg
    ldx #0
    bra @sign
@neg:
    .a8
    .i8
    ldx #$ff
@sign:
    .a8
    .i8
    stx z:$1B
    lda a:$0016
    tax
    lda a:$0600, x
    tay
    sty z:$1C
    rep #$20
    .a16
    pla
    clc
    adc z:$34
    bvc @nofix
    jsr fix24
@nofix:
    .a16
    sep #$20
    .a8
    inc a:$0016
    rep #$20
    .a16
    jmp @mac
@done:
    .a16
    pha
    lda #$0000
    tcd
    pla
    rts
.endproc

; A is the low 16 bits and $12 is the Acc24 high byte.
; Writes the signed value at $44 and its magnitude at $48. $3E is 1 if negative.
.proc split_acc
    rep #$20
    .a16
    sta a:$0040
    sep #$20
    .a8
    lda a:$0012
    sta a:$0042
    lda a:$0041
    bmi @lowneg
    stz a:$0046
    stz a:$0047
    bra @lowjoin
@lowneg:
    .a8
    lda #$ff
    sta a:$0046
    sta a:$0047
@lowjoin:
    .a8
    lda a:$0040
    sta a:$0044
    lda a:$0041
    sta a:$0045
    clc
    lda a:$0046
    adc a:$0042
    sta a:$0046
    lda a:$0042
    bmi @hineg
    lda #0
    bra @hiadd
@hineg:
    .a8
    lda #$ff
@hiadd:
    .a8
    adc a:$0047
    sta a:$0047
    lda a:$0047
    bmi @absneg
    stz a:$003e
    lda a:$0044
    sta a:$0048
    lda a:$0045
    sta a:$0049
    lda a:$0046
    sta a:$004a
    lda a:$0047
    sta a:$004b
    bra @wide
@absneg:
    .a8
    lda #1
    sta a:$003e
    lda a:$0044
    eor #$ff
    clc
    adc #1
    sta a:$0048
    lda a:$0045
    eor #$ff
    adc #0
    sta a:$0049
    lda a:$0046
    eor #$ff
    adc #0
    sta a:$004a
    lda a:$0047
    eor #$ff
    adc #0
    sta a:$004b
@wide:
    .a8
    lda a:$004a
    ora a:$004b
    beq @ok
    lda #1
    sta a:$0011
@ok:
    .a8
    rts
.endproc

; Product at $24. Signed shift at $32, in -8..15. Result stays at $24.
.proc apply_shift
    rep #$20
    .a16
    lda a:$0032
    bne @nz
    jmp @done
@nz:
    .a16
    bpl @right
    jmp @left
@right:
    .a16
    sep #$20
    .a8
    lda #1
    sta a:$0020
    stz a:$0021
    stz a:$0022
    stz a:$0023
    lda a:$0032
    dec a
    beq @add
@bit:
    .a8
    pha
    lda a:$0020
    asl a
    sta a:$0020
    lda a:$0021
    rol a
    sta a:$0021
    pla
    dec a
    bne @bit
@add:
    .a8
    clc
    lda a:$0024
    adc a:$0020
    sta a:$0024
    lda a:$0025
    adc a:$0021
    sta a:$0025
    lda a:$0026
    adc a:$0022
    sta a:$0026
    lda a:$0027
    adc a:$0023
    sta a:$0027
    lda a:$0032
    sta a:$0016
@rsh:
    .a8
    lda a:$0027
    lsr a
    sta a:$0027
    lda a:$0026
    ror a
    sta a:$0026
    lda a:$0025
    ror a
    sta a:$0025
    lda a:$0024
    ror a
    sta a:$0024
    dec a:$0016
    bne @rsh
    rts
@left:
    .a16
    eor #$ffff
    inc a
    sep #$20
    .a8
    sta a:$0016
@lsh:
    .a8
    lda a:$0016
    beq @done8
    lda a:$0024
    asl a
    sta a:$0024
    lda a:$0025
    rol a
    sta a:$0025
    lda a:$0026
    rol a
    sta a:$0026
    lda a:$0027
    rol a
    sta a:$0027
    bcs @bad
    dec a:$0016
    jmp @lsh
@bad:
    .a8
    lda #1
    sta a:$0011
    rts
@done:
    .a16
    sep #$20
    .a8
@done8:
    .a8
    rts
.endproc

.proc clamp_store
    sep #$20
    .a8
    lda a:$0026
    ora a:$0027
    bne @sat
    rep #$20
    .a16
    lda a:$0024
    cmp #$8000
    bcc @fits
    beq @edge
    jmp @sat16
@edge:
    .a16
    sep #$20
    .a8
    lda a:$003e
    bne @neg32
    jmp @sat16
@neg32:
    .a8
    rep #$20
    .a16
    lda #$8000
    jsr store16
    rts
@fits:
    .a16
    sep #$20
    .a8
    lda a:$003e
    beq @pos
    rep #$20
    .a16
    lda a:$0024
    eor #$ffff
    inc a
    jsr store16
    rts
@pos:
    .a8
    rep #$20
    .a16
    lda a:$0024
    jsr store16
    rts
@sat:
    .a8
    jmp @sat8
@sat16:
    .a16
    sep #$20
    .a8
@sat8:
    .a8
    rep #$20
    .a16
    inc a:$003c
    sep #$20
    .a8
    lda a:$003e
    bne @satneg
    rep #$20
    .a16
    lda #32767
    jsr store16
    rts
@satneg:
    .a8
    rep #$20
    .a16
    lda #$8000
    jsr store16
    rts
.endproc

.proc rescale_row
    jsr mac_row
    rep #$20
    .a16
    sta a:$0050
    sep #$20
    .a8
    lda a:$0011
    beq @go
    rts
@go:
    .a8
    rep #$20
    .a16
    lda a:$0050
    jsr split_acc
    lda a:$0011
    beq @mag
    rts
@mag:
    .a8
    lda a:$001e
    sta a:$0020
    stz a:$0021
    lda a:$0072
    sta a:$0022
    stz a:$0023
    jsr mul_u16
    clc
    lda a:$0024
    adc #128
    sta a:$0024
    lda a:$0025
    adc #0
    sta a:$0025
    lda a:$0026
    adc #0
    sta a:$0026
    bne @bad
    lda a:$0025
    sta a:$0074
    lda a:$0048
    sta a:$0020
    lda a:$0049
    sta a:$0021
    lda a:$0074
    sta a:$0022
    stz a:$0023
    jsr mul_u16
    sep #$20
    .a8
    lda a:$001f
    sta a:$002a
    stz a:$002b
    lda a:$0073
    sta a:$0028
    stz a:$0029
    lda a:$0030
    sta a:$002c
    stz a:$002d
    rep #$20
    .a16
    clc
    lda a:$002a
    adc a:$0028
    sec
    sbc #8
    sec
    sbc a:$002c
    sta a:$0032
    sec
    sbc #16
    bpl @bad16
    lda a:$0032
    clc
    adc #8
    bmi @bad16
    jsr apply_shift
    sep #$20
    .a8
    lda a:$0011
    beq @clamp
    rts
@clamp:
    .a8
    jsr clamp_store
    rts
@bad16:
    .a16
    sep #$20
    .a8
@bad:
    .a8
    lda #1
    sta a:$0011
    rts
.endproc

.proc copy_x
    sep #$30
    .a8
    .i8
    stz a:$0016
@loop:
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcs @done
    jsr read_byte
    ldx a:$0016
    sta a:$0610, x
    inc a:$0016
    jmp @loop
@done:
    .a8
    rts
.endproc

.proc copy_w
    sep #$30
    .a8
    .i8
    stz a:$0016
@loop:
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcs @done
    jsr read_byte
    ldx a:$0016
    sta a:$0600, x
    inc a:$0016
    jmp @loop
@done:
    .a8
    rts
.endproc

.proc run_rescale
    sep #$30
    .a8
    .i8
    stz a:$0011
    rep #$20
    .a16
    stz a:$003c
    sep #$20
    .a8
    jsr read_byte
    sta a:$0014
@case:
    .a8
    .i8
    lda a:$0014
    bne @one
    rep #$20
    .a16
    lda a:$003c
    jsr store16
    rts
@one:
    .a8
    .i8
    jsr read_byte
    sta a:$001a
    cmp #1
    bcs @noutlo
    jmp @bad
@noutlo:
    .a8
    .i8
    cmp #5
    bcc @nouthi
    jmp @bad
@nouthi:
    .a8
    .i8
    jsr read_byte
    sta a:$001c
    cmp #1
    bcs @ninlo
    jmp @bad
@ninlo:
    .a8
    .i8
    cmp #5
    bcc @ninhi
    jmp @bad
@ninhi:
    .a8
    .i8
    jsr read_byte
    sta a:$001e
    jsr read_byte
    sta a:$001f
    jsr read_byte
    sta a:$0030
    jsr copy_x
    lda a:$0011
    beq @rows
    rts
@rows:
    .a8
    lda a:$001a
@row:
    .a8
    cmp #0
    beq @nextcase
    pha
    jsr read_byte
    sta a:$0072
    jsr read_byte
    sta a:$0073
    jsr copy_w
    lda a:$0011
    beq @scale
    pla
    rts
@scale:
    .a8
    jsr rescale_row
    lda a:$0011
    beq @decrow
    pla
    rts
@decrow:
    .a8
    pla
    .a8
    dec a
    jmp @row
@nextcase:
    .a8
    dec a:$0014
    jmp @case
@bad:
    .a8
    lda #1
    sta a:$0011
    rts
.endproc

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
    ldx #$00ff
    lda #0
    tcd
    sep #$30
    .a8
    .i8
    phk
    plb
    stz a:$0010
    stz a:$0018
    rep #$20
    .a16
    lda #dir
    sta a:$0070
    sep #$20
    .a8
    jsr run_rescale
    lda #$01
    sta a:$0010
@forever:
    bra @forever
.endproc

marker:
    .byte "TOKENS4SNES-RESCALE", 0

dir:
    .byte 12
    ; m_x = 0
    .byte 1, 1, 0, 7, 11
    .byte 1
    .byte 128, 7, 1
    ; m_w = 0
    .byte 1, 1, 128, 7, 11
    .byte 5
    .byte 0, 7, 5
    ; zero activation
    .byte 1, 1, 128, 7, 11
    .byte 0
    .byte 128, 7, 9
    ; left shift, positive
    .byte 1, 1, 128, 7, 11
    .byte 5
    .byte 128, 7, 1
    ; round half up
    .byte 1, 1, 16, 10, 11
    .byte 3
    .byte 8, 10, 1
    ; negative left shift
    .byte 1, 1, 128, 7, 11
    .byte 5
    .byte 128, 7, $ff
    ; saturate positive
    .byte 1, 4, 226, 10, 11
    .byte 1, 1, 1, 1
    .byte 226, 9, 50, 50, 50, 50
    ; saturate negative
    .byte 1, 4, 226, 10, 11
    .byte 1, 1, 1, 1
    .byte 226, 9, $ce, $ce, $ce, $ce
    ; accumulator leaves signed 16 bits
    .byte 1, 4, 16, 11, 11
    .byte 127, 127, 127, 127
    .byte 8, 10, 127, 127, 127, 127
    ; mixed signs
    .byte 1, 4, 128, 8, 11
    .byte 127, 127, $fe, 0
    .byte 128, 8, 127, $81, 1, 0
    ; shift of zero
    .byte 1, 1, 16, 9, 11
    .byte 1
    .byte 8, 10, 5
    ; two rows
    .byte 2, 2, 128, 7, 11
    .byte 2, 3
    .byte 128, 7, 4, 0
    .byte 128, 7, 0, 1

.assert * < $ffc0, error, "rescale bench overflowed the header"

.segment "HEADER"
title:
    .byte "RESCALE"
    .res 21 - (* - title), $20
    .byte $20, $00, $05, $00, $01, $00, $00
    .word $0000
    .word $0000

.segment "VECTORS"
    .word $0000, $0000
    .word rti_stub, rti_stub, rti_stub, rti_stub
    .word $0000, rti_stub
    .word $0000, $0000
    .word rti_stub, $0000, rti_stub, rti_stub
    .word reset, rti_stub
