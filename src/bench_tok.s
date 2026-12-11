; Synthetic BPE bench. No model, no tok512.bin, and no ROM bank map.
;
; Direct page stays at $0000. Results are little-endian words at WRAM $0400:
; for each case, a token count, then that many ids. The directory after the
; marker is the only copy of the vocabulary and the strings. The host reads
; that same byte stream and calls bpe_encode.
;
; Lookup keeps the highest index. Merge ranking is a strict greater-than on
; the score bits, high byte first. That matches f32 ordering for the
; non-negative finite scores in this directory. An equal score keeps the
; earlier pair. The first candidate beats the "no merge yet" flag. This is
; not a 512-piece scan and it is not the production encoder.

.p816
.smart
.include "hw.inc"

.segment "CODE"

.proc rti_stub
    rti
.endproc

; Enter with A 16-bit and X 8-bit. The word in A is stored and the cursor moves.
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

.proc advance
    rep #$20
    .a16
    inc a:$0012
    sep #$20
    .a8
    rts
.endproc

.proc store_word
    rep #$20
    .a16
    lda a:$002c
    jsr store16
    sep #$20
    .a8
    rts
.endproc

; Piece id is the u16 at $2C. Count lives in $1C. More than 16 tokens faults.
.proc push_tok
    sep #$30
    .a8
    .i8
    lda a:$001c
    cmp #16
    bcc @ok
    lda #1
    sta a:$0011
    rts
@ok:
    .a8
    .i8
    asl a
    tax
    lda a:$002c
    sta a:$0600, x
    inx
    lda a:$002d
    sta a:$0600, x
    inc a:$001c
    rts
.endproc

; Buffer is $0320, length is $2A. Carry set and id in $2C on a hit.
; Scan from the last piece down, so the first hit is the highest index.
.proc lookup
    sep #$30
    .a8
    .i8
    lda a:$001f
    sta a:$002e
@scan:
    .a8
    .i8
    lda a:$002e
    bne @step
    clc
    rts
@step:
    .a8
    .i8
    dec a:$002e
    ldx a:$002e
    lda a:$0240, x
    cmp a:$002a
    bne @scan
    txa
    asl a
    asl a
    asl a
    tax
    ldy #0
@bytes:
    .a8
    .i8
    tya
    cmp a:$002a
    beq @hit
    lda a:$0260, x
    sta a:$0041
    lda a:$0320, y
    cmp a:$0041
    bne @scan
    inx
    iny
    jmp @bytes
@hit:
    .a8
    .i8
    lda a:$002e
    sta a:$002c
    stz a:$002d
    sec
    rts
.endproc

; Carry set when the score of id $2C is strictly above the four bytes at $26.
.proc score_gt
    sep #$30
    .a8
    .i8
    lda a:$002c
    asl a
    asl a
    tax
    lda a:$0203, x
    cmp a:$0029
    bcc @no
    bne @yes
    lda a:$0202, x
    cmp a:$0028
    bcc @no
    bne @yes
    lda a:$0201, x
    cmp a:$0027
    bcc @no
    bne @yes
    lda a:$0200, x
    cmp a:$0026
    bcc @no
    beq @no
@yes:
    .a8
    .i8
    sec
    rts
@no:
    .a8
    .i8
    clc
    rts
.endproc

.proc copy_score
    sep #$30
    .a8
    .i8
    lda a:$002c
    asl a
    asl a
    tax
    lda a:$0200, x
    sta a:$0026
    lda a:$0201, x
    sta a:$0027
    lda a:$0202, x
    sta a:$0028
    lda a:$0203, x
    sta a:$0029
    rts
.endproc

; Concatenate the pieces for tokens[$1D] and tokens[$1D+1] into $0320.
; An id outside the vocabulary sets the fault flag.
.proc concat_pair
    sep #$30
    .a8
    .i8
    lda a:$001d
    asl a
    tax
    lda a:$0600, x
    sta a:$002e
    inx
    lda a:$0600, x
    beq @lo1
    jmp @bad
@lo1:
    .a8
    .i8
    lda a:$002e
    cmp a:$001f
    bcc @ok1
    jmp @bad
@ok1:
    .a8
    .i8
    tax
    lda a:$0240, x
    sta a:$0042
    txa
    asl a
    asl a
    asl a
    sta a:$0040
    ldx a:$0040
    ldy #0
@c1:
    .a8
    .i8
    tya
    cmp a:$0042
    beq @second
    lda a:$0260, x
    sta a:$0320, y
    inx
    iny
    jmp @c1
@second:
    .a8
    .i8
    lda a:$001d
    clc
    adc #1
    asl a
    tax
    lda a:$0600, x
    sta a:$002e
    inx
    lda a:$0600, x
    beq @lo2
    jmp @bad
@lo2:
    .a8
    .i8
    lda a:$002e
    cmp a:$001f
    bcc @ok2
    jmp @bad
@ok2:
    .a8
    .i8
    tax
    lda a:$0240, x
    sta a:$0046
    txa
    asl a
    asl a
    asl a
    sta a:$0044
    ldx a:$0044
    stz a:$0048
@c2:
    .a8
    .i8
    lda a:$0048
    cmp a:$0046
    beq @done
    lda a:$0260, x
    sta a:$0320, y
    inx
    iny
    inc a:$0048
    jmp @c2
@done:
    .a8
    .i8
    tya
    sta a:$002a
    rts
@bad:
    .a8
    .i8
    lda #1
    sta a:$0011
    stz a:$002a
    rts
.endproc

; tokens[bi] = best id, then close the gap at bi+1.
.proc apply_merge
    sep #$30
    .a8
    .i8
    lda a:$0024
    asl a
    tax
    lda a:$0022
    sta a:$0600, x
    inx
    lda a:$0023
    sta a:$0600, x
    lda a:$0024
    sta a:$001a
    inc a:$001a
@shift:
    .a8
    .i8
    lda a:$001a
    clc
    adc #1
    cmp a:$001c
    bcs @shrink
    lda a:$001a
    clc
    adc #1
    asl a
    tax
    lda a:$0600, x
    sta a:$0030
    inx
    lda a:$0600, x
    sta a:$0031
    lda a:$001a
    asl a
    tax
    lda a:$0030
    sta a:$0600, x
    inx
    lda a:$0031
    sta a:$0600, x
    inc a:$001a
    jmp @shift
@shrink:
    .a8
    .i8
    dec a:$001c
    rts
.endproc

.proc merge_all
@round:
    .a8
    .i8
    sep #$30
    lda a:$001c
    cmp #2
    bcs @scan
    rts
@scan:
    .a8
    .i8
    stz a:$0020
    stz a:$001d
@pair:
    .a8
    .i8
    lda a:$001d
    clc
    adc #1
    cmp a:$001c
    bcc @body
    jmp @apply
@body:
    .a8
    .i8
    jsr concat_pair
    lda a:$0011
    beq @live
    rts
@live:
    .a8
    .i8
    jsr lookup
    bcc @next
    lda a:$0020
    beq @take
    jsr score_gt
    bcc @next
@take:
    .a8
    .i8
    lda #1
    sta a:$0020
    lda a:$002c
    sta a:$0022
    lda a:$002d
    sta a:$0023
    lda a:$001d
    sta a:$0024
    stz a:$0025
    jsr copy_score
@next:
    .a8
    .i8
    inc a:$001d
    jmp @pair
@apply:
    .a8
    .i8
    lda a:$0020
    bne @do
    rts
@do:
    .a8
    .i8
    jsr apply_merge
    jmp @round
.endproc

; UTF-8 width of the lead byte in A. No continuation check, same as the host.
.proc utf8_clen
    sep #$30
    .a8
    .i8
    cmp #$80
    bcc @one
    sta a:$0041
    and #$e0
    cmp #$c0
    beq @two
    lda a:$0041
    and #$f0
    cmp #$e0
    beq @three
    lda #4
    rts
@one:
    .a8
    .i8
    lda #1
    rts
@two:
    .a8
    .i8
    lda #2
    rts
@three:
    .a8
    .i8
    lda #3
    rts
.endproc

; Leading space, then characters, then merges. Text length is $1B.
.proc seed_and_merge
    sep #$30
    .a8
    .i8
    lda #$20
    sta a:$0320
    lda #1
    sta a:$002a
    jsr lookup
    bcc @nospace
    jsr push_tok
@nospace:
    .a8
    .i8
    stz a:$001a
@chars:
    .a8
    .i8
    lda a:$001a
    cmp a:$001b
    bcc @one
    jmp @merges
@one:
    .a8
    .i8
    ldx a:$001a
    lda a:$0300, x
    jsr utf8_clen
    sta a:$001d
    lda a:$001a
    clc
    adc a:$001d
    cmp a:$001b
    bcc @fit
    beq @fit
    lda a:$001b
    sec
    sbc a:$001a
    sta a:$001d
@fit:
    .a8
    .i8
    ldy #0
    ldx a:$001a
@cc:
    .a8
    .i8
    tya
    cmp a:$001d
    beq @look
    lda a:$0300, x
    sta a:$0320, y
    inx
    iny
    jmp @cc
@look:
    .a8
    .i8
    tya
    sta a:$002a
    jsr lookup
    bcs @found
    jmp @fallback
@found:
    .a8
    .i8
    jsr push_tok
    jmp @advance
@fallback:
    .a8
    .i8
    ldy #0
    ldx a:$001a
@fb:
    .a8
    .i8
    tya
    cmp a:$001d
    beq @advance
    lda a:$0300, x
    clc
    adc #3
    sta a:$002c
    stz a:$002d
    bcc @nc
    inc a:$002d
@nc:
    .a8
    .i8
    txa
    sta a:$0016
    tya
    sta a:$0040
    jsr push_tok
    ldx a:$0016
    ldy a:$0040
    inx
    iny
    jmp @fb
@advance:
    .a8
    .i8
    lda a:$001a
    clc
    adc a:$001d
    sta a:$001a
    jmp @chars
@merges:
    .a8
    .i8
    jsr merge_all
    rts
.endproc

.proc store_tokens
    sep #$30
    .a8
    .i8
    lda a:$001c
    sta a:$002c
    stz a:$002d
    jsr store_word
    stz a:$0016
@loop:
    .a8
    .i8
    lda a:$0016
    cmp a:$001c
    bcc @one
    rts
@one:
    .a8
    .i8
    lda a:$0016
    asl a
    tax
    lda a:$0600, x
    sta a:$002c
    inx
    lda a:$0600, x
    sta a:$002d
    jsr store_word
    inc a:$0016
    jmp @loop
.endproc

; flags, text length, text bytes. Bit 0 is BOS, bit 1 is EOS.
.proc encode_case
    sep #$30
    .a8
    .i8
    stz a:$001c
    lda ($12)
    sta a:$001e
    jsr advance
    lda ($12)
    sta a:$001b
    jsr advance
    cmp #17
    bcc @lenok
    lda #1
    sta a:$0011
    rts
@lenok:
    .a8
    .i8
    ldy #0
@copy:
    .a8
    .i8
    tya
    cmp a:$001b
    bcs @flags
    lda ($12)
    sta a:$0300, y
    jsr advance
    iny
    jmp @copy
@flags:
    .a8
    .i8
    lda a:$001e
    and #$01
    beq @nobos
    lda #1
    sta a:$002c
    stz a:$002d
    jsr push_tok
@nobos:
    .a8
    .i8
    lda a:$001b
    beq @eos
    jsr seed_and_merge
@eos:
    .a8
    .i8
    lda a:$001e
    and #$02
    beq @out
    lda #2
    sta a:$002c
    stz a:$002d
    jsr push_tok
@out:
    .a8
    .i8
    jsr store_tokens
    rts
.endproc

.proc load_vocab
    sep #$30
    .a8
    .i8
    lda ($12)
    sta a:$001f
    jsr advance
    cmp #17
    bcc @okn
    lda #1
    sta a:$0011
    rts
@okn:
    .a8
    .i8
    stz a:$0016
@piece:
    .a8
    .i8
    lda a:$0016
    cmp a:$001f
    bcc @body
    rts
@body:
    .a8
    .i8
    lda a:$0016
    asl a
    asl a
    tax
    ldy #4
@score:
    .a8
    .i8
    lda ($12)
    sta a:$0200, x
    jsr advance
    inx
    dey
    bne @score
    ldx a:$0016
    lda ($12)
    sta a:$0240, x
    jsr advance
    cmp #9
    bcc @lenok
    lda #1
    sta a:$0011
    rts
@lenok:
    .a8
    .i8
    sta a:$0042
    lda a:$0016
    asl a
    asl a
    asl a
    tax
    ldy #0
@pb:
    .a8
    .i8
    tya
    cmp a:$0042
    beq @next
    lda ($12)
    sta a:$0260, x
    jsr advance
    inx
    iny
    jmp @pb
@next:
    .a8
    .i8
    inc a:$0016
    jmp @piece
.endproc

.proc run_tok
    sep #$30
    .a8
    .i8
    stz a:$0011
    jsr load_vocab
    lda a:$0011
    beq @cases
    rts
@cases:
    .a8
    .i8
    lda ($12)
    sta a:$0014
    jsr advance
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
    jsr encode_case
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
    jsr run_tok
    lda #$01
    sta a:$0010
@forever:
    bra @forever
.endproc

marker:
    .byte "TOKENS4SNES-TOKBENCH", 0

; Twelve pieces. " a" is stored twice so lookup must keep the later index.
; "ab" and "bc" share a score so the earlier pair must win. The last piece
; is U+00E9. Byte $05 is not a piece; its fallback id is 8, which is "bc".
dir:
    .byte 12
    .dword $3f000000
    .byte 5
    .byte "<unk>"
    .dword $3f000000
    .byte 3
    .byte "<s>"
    .dword $3f000000
    .byte 4
    .byte "</s>"
    .dword $3f800000
    .byte 1
    .byte " "
    .dword $3f800000
    .byte 1
    .byte "a"
    .dword $3f800000
    .byte 1
    .byte "b"
    .dword $3f800000
    .byte 1
    .byte "c"
    .dword $40400000
    .byte 2
    .byte "ab"
    .dword $40400000
    .byte 2
    .byte "bc"
    .dword $3dcccccd
    .byte 2
    .byte " a"
    .dword $40200000
    .byte 2
    .byte " a"
    .dword $40000000
    .byte 2
    .byte $c3, $a9
    .byte 8
    .byte 1
    .byte 0
    .byte 3
    .byte 0
    .byte 0
    .byte 1
    .byte "a"
    .byte 0
    .byte 2
    .byte "ab"
    .byte 0
    .byte 3
    .byte "abc"
    .byte 3
    .byte 1
    .byte "b"
    .byte 0
    .byte 1
    .byte $05
    .byte 0
    .byte 2
    .byte $c3, $a9

.assert * < $ffc0, error, "tok bench overflowed the header"

.segment "HEADER"
title:
    .byte "TOK BENCH"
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
