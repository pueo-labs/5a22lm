; 512-logit sampler scan. No model and no ROM bank map.
;
; Direct page stays at $0000. Each row is 512 signed logits at WRAM $0800.
; Results are little-endian words at $0400: the chosen id, then the LFSR.
; The kept top-k list is at most 8. The scan that builds it walks the whole
; row. Scores for the draw come from the exp table. This is not the
; production matrix product.
;
; Repetition penalty uses a 512-bit seen set, so a repeated recent id is
; applied once. Ids are 16-bit. Ties in the greedy scan keep the lower id.

.p816
.smart
.include "hw.inc"

EXP_OFF = 2048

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

.proc read_word
    rep #$20
    .a16
    lda ($12)
    inc a:$0012
    inc a:$0012
    rts
.endproc

.proc read_byte
    sep #$20
    .a8
    lda ($12)
    sta a:$003f
    rep #$20
    .a16
    inc a:$0012
    sep #$20
    .a8
    lda a:$003f
    rts
.endproc

.proc i16_gt_max
    .a16
    .i8
    pha
    sec
    sbc a:$0050
    beq @no
    bvs @flip
    bra @sign
@flip:
    .a16
    eor #$8000
@sign:
    .a16
    bmi @no
    pla
    sec
    rts
@no:
    .a16
    pla
    clc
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

.proc mul_shift8
    sep #$30
    .a8
    .i8
    jsr mul_u16
    rep #$20
    .a16
    lda a:$0025
    sep #$20
    .a8
    rts
.endproc

.proc lfsr_next
    rep #$20
    .a16
    lda a:$0032
    bne @nz
    lda #$ace1
@nz:
    .a16
    lsr a
    bcc @nos
    eor #$b400
@nos:
    .a16
    sta a:$0032
    sep #$20
    .a8
    rts
.endproc

.proc store_result
    rep #$20
    .a16
    lda a:$0052
    jsr store16
    rep #$20
    .a16
    lda a:$0032
    jsr store16
    sep #$20
    .a8
    rts
.endproc

; $20 is the fill word. $1E is the row length. $40 becomes the byte count.
.proc fill_row
    rep #$20
    .a16
    lda a:$001e
    asl a
    sta a:$0040
    rep #$10
    .i16
    ldx #0
@loop:
    .a16
    .i16
    txa
    cmp a:$0040
    bcs @done
    lda a:$0020
    sta a:$0800, x
    inx
    inx
    jmp @loop
@done:
    .a16
    .i16
    sep #$30
    .a8
    .i8
    rts
.endproc

.proc apply_overs
    sep #$30
    .a8
    .i8
    jsr read_byte
    sta a:$0046
@one:
    .a8
    .i8
    lda a:$0046
    beq @done
    jsr read_word
    .a16
    sta a:$0048
    jsr read_word
    .a16
    sta a:$004a
    lda a:$0048
    cmp a:$001e
    bcc @ok
    sep #$20
    .a8
    lda #1
    sta a:$0011
    rts
@ok:
    .a16
    rep #$10
    .i16
    lda a:$0048
    asl a
    tax
    lda a:$004a
    sta a:$0800, x
    sep #$30
    .a8
    .i8
    dec a:$0046
    jmp @one
@done:
    .a8
    .i8
    rts
.endproc

.proc apply_rep
    sep #$30
    .a8
    .i8
    lda a:$001b
    bne @on
    rts
@on:
    .a8
    .i8
    lda a:$0034
    bne @has
    rts
@has:
    .a8
    .i8
    ldx #0
    lda #0
@clr:
    .a8
    .i8
    sta a:$0e00, x
    inx
    cpx #64
    bne @clr
    stz a:$0016
    stz a:$0017
@slot:
    .a8
    .i8
    lda a:$0016
    cmp a:$0034
    bcc @body
    rts
@body:
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0070, x
    sta a:$0038
    cmp a:$001e
    bcc @in
    jmp @skip
@in:
    .a16
    lda a:$0038
    and #$0007
    sep #$30
    .a8
    .i8
    tax
    lda #1
    cpx #0
    beq @gotbit
@shbit:
    .a8
    .i8
    asl a
    dex
    bne @shbit
@gotbit:
    .a8
    .i8
    sta a:$003a
    rep #$20
    .a16
    lda a:$0038
    lsr a
    lsr a
    lsr a
    sep #$30
    .a8
    .i8
    tax
    lda a:$0e00, x
    sta a:$003c
    and a:$003a
    bne @skip
    lda a:$003c
    ora a:$003a
    sta a:$0e00, x
    rep #$30
    .a16
    .i16
    lda a:$0038
    asl a
    tax
    lda a:$0800, x
    beq @zero
    bmi @neg
    sta a:$0020
    sep #$30
    .a8
    .i8
    lda #213
    sta a:$0022
    stz a:$0023
    jsr mul_shift8
    rep #$30
    .a16
    .i16
    sta a:$0020
    lda a:$0038
    asl a
    tax
    lda a:$0020
    sta a:$0800, x
    jmp @skip
@neg:
    .a16
    .i16
    eor #$ffff
    inc a
    sta a:$0020
    sep #$30
    .a8
    .i8
    rep #$20
    .a16
    lda #307
    sta a:$0022
    sep #$20
    .a8
    jsr mul_shift8
    rep #$30
    .a16
    .i16
    ; A negative repetition penalty may exceed the signed magnitude range.
    cmp #$8000
    bcc :+
    lda #$8000
:
    eor #$ffff
    inc a
    sta a:$0020
    lda a:$0038
    asl a
    tax
    lda a:$0020
    sta a:$0800, x
    jmp @skip
@zero:
    .a16
    .i16
    sep #$30
    .a8
    .i8
@skip:
    .a8
    .i8
    sep #$30
    inc a:$0016
    jmp @slot
.endproc

.proc greedy
    rep #$20
    .a16
    lda a:$0800
    sta a:$0050
    stz a:$0052
    lda #1
    sta a:$0016
@scan:
    .a16
    lda a:$0016
    cmp a:$001e
    bcs @out
    asl a
    rep #$10
    .i16
    tax
    lda a:$0800, x
    jsr i16_gt_max
    bcc @keep
    sta a:$0050
    lda a:$0016
    sta a:$0052
@keep:
    .a16
    inc a:$0016
    sep #$10
    .i8
    jmp @scan
@out:
    .a16
    jsr store_result
    rts
.endproc

; $1C is the kept count. $1E is the 16-bit row length, so its high byte is $1F.
.proc topk_fill
    sep #$30
    .a8
    .i8
    stz a:$001c
    stz a:$0016
    stz a:$0017
    stz a:$0039
@el:
    .a8
    .i8
    rep #$20
    .a16
    lda a:$0016
    cmp a:$001e
    bcc @more
    sep #$30
    .a8
    .i8
    rts
@more:
    .a16
    sep #$30
    .a8
    .i8
    lda a:$001c
    cmp a:$001d
    bcs @full
    lda a:$001c
    asl a
    tax
    rep #$20
    .a16
    lda a:$0016
    sta a:$0c00, x
    asl a
    rep #$10
    .i16
    tax
    lda a:$0800, x
    sta a:$004a
    sep #$30
    .a8
    .i8
    lda a:$001c
    asl a
    tax
    rep #$20
    .a16
    lda a:$004a
    sta a:$0c20, x
    sep #$20
    .a8
    inc a:$001c
    jmp @step
@full:
    .a8
    .i8
    stz a:$0038
    lda #1
    sta a:$003a
@min:
    .a8
    .i8
    lda a:$003a
    cmp a:$001d
    bcs @have
    lda a:$003a
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c20, x
    pha
    lda a:$0038
    and #$00ff
    asl a
    tax
    lda a:$0c20, x
    sta a:$0050
    pla
    cmp a:$0050
    beq @idtie
    jsr i16_gt_max
    bcs @notmin
    jmp @takemin
@idtie:
    .a16
    sep #$30
    .a8
    .i8
    lda a:$003a
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    pha
    sep #$20
    .a8
    lda a:$0038
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    sta a:$0050
    pla
    cmp a:$0050
    bcc @notmin16
    beq @notmin16
@takemin:
    .a8
    .i8
    sep #$30
    lda a:$003a
    sta a:$0038
    jmp @nextj
@notmin:
    .a16
    sep #$30
    .a8
    .i8
@notmin16:
    .a8
    .i8
    sep #$30
@nextj:
    .a8
    .i8
    sep #$30
    inc a:$003a
    jmp @min
@have:
    .a8
    .i8
    rep #$20
    .a16
    lda a:$0016
    asl a
    rep #$10
    .i16
    tax
    lda a:$0800, x
    sta a:$004a
    sep #$30
    .a8
    .i8
    lda a:$0038
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c20, x
    sta a:$0050
    lda a:$004a
    jsr i16_gt_max
    bcc @step
    sep #$30
    .a8
    .i8
    lda a:$0038
    asl a
    tax
    rep #$20
    .a16
    lda a:$0016
    sta a:$0c00, x
    sep #$20
    .a8
    lda a:$0038
    asl a
    tax
    rep #$20
    .a16
    lda a:$004a
    sta a:$0c20, x
@step:
    .a8
    .i8
    sep #$30
    rep #$20
    .a16
    inc a:$0016
    jmp @el
.endproc

.proc sort_top
    sep #$30
    .a8
    .i8
    lda a:$001c
    cmp #2
    bcs @pass
    rts
@pass:
    .a8
    .i8
    stz a:$0038
    stz a:$0016
@pair:
    .a8
    .i8
    lda a:$0016
    clc
    adc #1
    cmp a:$001c
    bcc @contpair
    jmp @passdone
@contpair:
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c20, x
    pha
    lda a:$0016
    and #$00ff
    inc a
    asl a
    tax
    lda a:$0c20, x
    sta a:$0050
    pla
    cmp a:$0050
    beq @ids
    jsr i16_gt_max
    bcs @noswap
    jmp @swap
@ids:
    .a16
    sep #$30
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    pha
    lda a:$0016
    and #$00ff
    inc a
    asl a
    tax
    lda a:$0c00, x
    sta a:$0050
    pla
    cmp a:$0050
    bcc @noswap16
    beq @noswap16
@swap:
    .a8
    .i8
    sep #$30
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    sta a:$0056
    lda a:$0c02, x
    sta a:$0c00, x
    lda a:$0056
    sta a:$0c02, x
    lda a:$0c20, x
    sta a:$0056
    lda a:$0c22, x
    sta a:$0c20, x
    lda a:$0056
    sta a:$0c22, x
    sep #$20
    .a8
    lda #1
    sta a:$0038
    jmp @nextp
@noswap:
    .a16
    sep #$30
    .a8
    .i8
@noswap16:
    .a8
    .i8
    sep #$30
@nextp:
    .a8
    .i8
    sep #$30
    inc a:$0016
    jmp @pair
@passdone:
    .a8
    .i8
    lda a:$0038
    beq @done
    jmp @pass
@done:
    .a8
    .i8
    rts
.endproc

.proc sample_weights
    sep #$30
    .a8
    .i8
    stz a:$0060
    stz a:$0061
    stz a:$0062
    stz a:$0063
    stz a:$0016
@el:
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcc @body
    rts
@body:
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c20
    sec
    sbc a:$0c20, x
    sta a:$0020
    lda a:$0030
    sta a:$0022
    sep #$20
    .a8
    jsr mul_u16
    clc
    lda a:$0024
    adc #64
    sta a:$0024
    lda a:$0025
    adc #0
    sta a:$0025
    lda a:$0026
    adc #0
    sta a:$0026
    lda a:$0027
    adc #0
    sta a:$0027
    ldx #7
@sh:
    .a8
    .i8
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
    dex
    bne @sh
    lda a:$0026
    ora a:$0027
    bne @zero
    rep #$20
    .a16
    lda a:$0024
    cmp #768
    bcs @zero16
    asl a
    rep #$10
    .i16
    tax
    lda luts + EXP_OFF, x
    sta a:$0054
    sep #$30
    .a8
    .i8
    jmp @store
@zero16:
    .a16
    sep #$30
    .a8
    .i8
@zero:
    .a8
    .i8
    stz a:$0054
    stz a:$0055
@store:
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0054
    sta a:$0c40, x
    clc
    adc a:$0060
    sta a:$0060
    lda a:$0062
    adc #0
    sta a:$0062
    sep #$20
    .a8
    inc a:$0016
    jmp @el
.endproc

.proc sample_thresh
    sep #$30
    .a8
    .i8
    rep #$20
    .a16
    lda a:$0032
    sta a:$0020
    lda a:$0060
    sta a:$0022
    sep #$20
    .a8
    jsr mul_u16
    rep #$20
    .a16
    lda a:$0026
    sta a:$0064
    lda a:$0032
    sta a:$0020
    lda a:$0062
    sta a:$0022
    sep #$20
    .a8
    jsr mul_u16
    rep #$20
    .a16
    clc
    lda a:$0064
    adc a:$0024
    sta a:$0064
    lda a:$0026
    adc #0
    sta a:$0066
    sep #$20
    .a8
    rts
.endproc

.proc sample_draw
    sep #$30
    .a8
    .i8
    lda a:$0060
    ora a:$0061
    ora a:$0062
    ora a:$0063
    bne @nz
    rep #$20
    .a16
    lda a:$0c00
    sta a:$0052
    jsr store_result
    rts
@nz:
    .a8
    .i8
    jsr sample_thresh
    stz a:$0068
    stz a:$0069
    stz a:$006a
    stz a:$006b
    stz a:$0016
@el:
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcs @last
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c40, x
    clc
    adc a:$0068
    sta a:$0068
    lda a:$006a
    adc #0
    sta a:$006a
    sec
    lda a:$0064
    sbc a:$0068
    lda a:$0066
    sbc a:$006a
    sep #$20
    .a8
    bcs @next
    lda a:$0016
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    sta a:$0052
    jsr store_result
    rts
@next:
    .a8
    .i8
    inc a:$0016
    jmp @el
@last:
    .a8
    .i8
    lda a:$001c
    sec
    sbc #1
    asl a
    tax
    rep #$20
    .a16
    lda a:$0c00, x
    sta a:$0052
    jsr store_result
    rts
.endproc

.proc sample_one
    sep #$30
    .a8
    .i8
    jsr apply_rep
    sep #$30
    .a8
    .i8
    lda a:$001d
    cmp #2
    bcs @stoch
    jsr greedy
    rts
@stoch:
    .a8
    .i8
    jsr topk_fill
    jsr sort_top
    jsr sample_weights
    jsr lfsr_next
    jsr sample_draw
    rts
.endproc

.proc run_scan
    sep #$30
    .a8
    .i8
    stz a:$0011
    jsr read_byte
    sta a:$0014
@case:
    .a8
    .i8
    sep #$30
    lda a:$0014
    bne @one
    rts
@one:
    .a8
    .i8
    jsr read_word
    .a16
    sta a:$001e
    beq @badn
    cmp #513
    bcc @nok
@badn:
    .a16
    sep #$20
    .a8
    lda #1
    sta a:$0011
    rts
@nok:
    .a16
    sep #$30
    .a8
    .i8
    jsr read_byte
    sta a:$001d
    cmp #9
    bcc @kook
    lda #1
    sta a:$0011
    rts
@kook:
    .a8
    .i8
    jsr read_word
    .a16
    sta a:$0030
    jsr read_word
    .a16
    sta a:$0032
    sep #$30
    .a8
    .i8
    jsr read_byte
    sta a:$001b
    jsr read_byte
    sta a:$0034
    cmp #5
    bcc @rok
    lda #1
    sta a:$0011
    rts
@rok:
    .a8
    .i8
    stz a:$0016
    stz a:$0017
@rec:
    .a8
    .i8
    lda a:$0016
    cmp a:$0034
    bcs @filled
    lda a:$0016
    asl a
    tax
    jsr read_word
    .a16
    sta a:$0070, x
    sep #$20
    .a8
    inc a:$0016
    jmp @rec
@filled:
    .a8
    .i8
    jsr read_word
    .a16
    sta a:$0020
    jsr fill_row
    jsr apply_overs
    sep #$20
    .a8
    lda a:$0011
    beq @go
    rts
@go:
    .a8
    jsr sample_one
    sep #$30
    .a8
    .i8
    dec a:$0014
    jmp @case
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
    sta a:$0012
    sep #$20
    .a8
    jsr run_scan
    lda #$01
    sta a:$0010
@forever:
    bra @forever
.endproc

marker:
    .byte "TOKENS4SNES-SCANBENCH", 0

dir:
    .byte 9
    .word 512
    .byte 0
    .word 16
    .word $ace1
    .byte 0
    .byte 0
    .word 0
    .byte 3
    .word 0, 5
    .word 256, 9
    .word 511, 9
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 0
    .byte 0
    .word 1
    .byte 1
    .word 511, 100
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 0
    .byte 0
    .word 0
    .byte 2
    .word 0, 50
    .word 400, 40
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 1
    .byte 1
    .word 511
    .word 0
    .byte 2
    .word 510, 80
    .word 511, 100
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 1
    .byte 2
    .word 511, 511
    .word 0
    .byte 2
    .word 510, 80
    .word 511, 100
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 1
    .byte 1
    .word 511
    .word 0
    .byte 2
    .word 510, 90
    .word 511, 100
    .word 512
    .byte 1
    .word 16
    .word $ace1
    .byte 1
    .byte 2
    .word 511, 37
    .word $ff38
    .byte 3
    .word 37, $8000
    .word 400, $ffa6
    .word 511, $ff9c
    .word 512
    .byte 2
    .word 16
    .word 1
    .byte 0
    .byte 0
    .word 0
    .byte 3
    .word 100, 30
    .word 200, 20
    .word 400, 10
    .word 512
    .byte 8
    .word 16
    .word $ace1
    .byte 0
    .byte 0
    .word 0
    .byte 8
    .word 504, 8
    .word 505, 9
    .word 506, 10
    .word 507, 11
    .word 508, 12
    .word 509, 13
    .word 510, 14
    .word 511, 15

.include "scan_luts.inc"

.assert * < $ffc0, error, "scan bench overflowed the header"

.segment "HEADER"
title:
    .byte "SCAN BENCH"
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
