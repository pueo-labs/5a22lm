; Greedy DRY uses the longest nonoverlapping suffix leading to each candidate.
; INPUT and OUTPUT are separate so legal-tool scores remain canonical.
.proc dry_logits
    .a16
    .i16
    ldx #0
@copy:
    lda a:$1800,x
    sta f:$7e3400,x
    inx
    inx
    cpx #1024
    bne @copy
    lda a:SEQ_POS
    inc a
    asl a
    sta a:$00f0      ; exclusive history end in bytes
    lda #4
    sta a:$00f2      ; earlier candidate's offset
@candidate:
    lda a:$00f2
    cmp a:$00f0
    bcc :+
    rts
:
    sec
    lda a:$00f0
    sbc a:$00f2
    cmp a:$00f2
    bcc :+
    lda a:$00f2
:
    cmp #12
    bcc :+
    lda #12
:
    sta a:$00f4      ; stop before overlap or six matched tokens
    ldy #0
@compare:
    cpy a:$00f4
    beq @match
    tya
    eor #$ffff
    dec a            ; -matched_bytes - 2
    sta a:$00f6
    clc
    adc a:$00f2
    tax
    lda f:$7e3c00,x
    sta a:$00f8
    lda a:$00f6
    clc
    adc a:$00f0
    tax
    lda f:$7e3c00,x
    cmp a:$00f8
    bne @match
    iny
    iny
    bra @compare
@match:
    cpy #4
    bcc @next
    ldx a:$00f2
    lda f:$7e3c00,x
    asl a
    tax
    ; The difference from the original logit is the effective penalty
    ; already applied. Repeated matches need no second per-token table.
    lda penalties-4,y
    sta a:$00f8
    lda f:$7e3400,x
    sta a:$00f6
    lda a:$1800,x
    sec
    sbc a:$00f6
    cmp a:$00f8
    bcs @next
    lda a:$1800,x
    sec
    sbc a:$00f8
    bvc :+
    lda #$8000
:
    sta f:$7e3400,x
@next:
    inc a:$00f2
    inc a:$00f2
    jmp @candidate
penalties: .word 420,840,1680,3360,6720
.endproc
