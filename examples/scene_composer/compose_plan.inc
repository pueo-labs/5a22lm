; Keyword planner, objects and set dressing. Mirrors parse, build_objects
; and dress in composer_ref.rs.
PL_POS = $03c0
PL_START = $03c2
PL_LEX = $03c4
PL_IDX = $03c6
PL_K = $03c8
PL_Y = $03ca
PL_PENDING = $03cc
PL_GROUP = $03ce
PL_COUNT = $03d0
PL_HOME = $03d2
PL_I = $03d4
PL_CODE = $03d6
PL_SI = $03d8
PL_N = $03da
PL_C = $03dc
PL_SMALL = $03e0              ; up to 8 object indices
PL_NSMALL = $03e8

; Caption number in A. Fills WORDS with one lexicon code per word.
.proc tokenize
    .a16
    .i16
    ldy #cap_text
    asl a
    sty PSTR
    clc
    adc PSTR
    tax
    lda f:$000000,x
    sta PSTR
    stz PSTR+2
    stz NWORDS
    ldy #0
@skip:
    lda [PSTR],y
    and #$00ff
    bne :+
    rts
:   cmp #' '
    bne @word
    iny
    bra @skip
@word:
    sty PL_START
    stz PL_LEX
    stz PL_IDX
@entry:
    ldx PL_LEX
    lda f:lex_text,x
    and #$00ff
    bne @compare
    lda #$ff                   ; not in the lexicon
    bra @store
@compare:
    ldy PL_START
    ldx PL_LEX
@char:
    lda [PSTR],y
    and #$00ff
    cmp #' '
    bne :+
    lda #0
:   sta PL_K
    lda f:lex_text,x
    and #$00ff
    cmp PL_K
    bne @miss
    cmp #0
    beq @match
    inx
    iny
    bra @char
@miss:
    ldx PL_LEX
@seek:
    lda f:lex_text,x
    inx
    and #$00ff
    bne @seek
    stx PL_LEX
    inc PL_IDX
    bra @entry
@match:
    ldx PL_IDX
    lda f:lex_code,x
    and #$00ff
@store:
    ldx NWORDS
    cpx #16
    bcs @next
    sep #$20
    .a8
    sta a:WORDS,x
    rep #$20
    .a16
    inc NWORDS
@next:
    ldy PL_START
@end:
    lda [PSTR],y
    and #$00ff
    bne *+5
    jmp @skip
    cmp #' '
    bne *+5
    jmp @skip
    iny
    bra @end
.endproc

; Byte at WORDS+A, zero-extended.
.macro LDWORD
    tax
    lda a:WORDS,x
    and #$00ff
.endmacro

.proc parse
    .a16
    .i16
    lda #$ff
    sta KIT
    sta TIME
    sta PL_HOME
    stz GALLERY
    stz NITEMS
    stz NPRELS
    stz NPSRELS
    stz PL_PENDING
    stz PL_GROUP
    lda #1
    sta PL_COUNT
    stz PL_I
@loop:
    lda PL_I
    cmp NWORDS
    bcc :+
    jmp @post
:   LDWORD
    sta PL_CODE
    cmp #$ff
    bne :+
    jmp @next
:   cmp #$80
    bne :+
    jmp @next
:   cmp #$90
    bcs *+5
    jmp @key
    cmp #$93
    bcs @count
    sec
    sbc #$90
    sta TIME
    stz PL_PENDING
    jmp @next
@count:
    cmp #$a2
    beq @num
    cmp #$a3
    bne @rel
@num:
    sec
    sbc #$a0
    sta PL_COUNT
    jmp @next
@rel:
    cmp #$b1
    bcc @setting
    cmp #$b5
    bcs @setting
    sec
    sbc #$b0
    sta PL_PENDING
    jmp @next
@setting:
    cmp #$c0
    bcs :+
    jmp @next
:   and #$fff7
    cmp #$c0
    bne :+
    stz KIT
    bra @kitset
:   cmp #$c1
    bne :+
    lda #1
    sta KIT
    bra @kitset
:   pha
    lda #2
    sta KIT
    pla
    cmp #$c3
    bne @kitset
    lda #1
    sta GALLERY
@kitset:
    ; A setting word before a concept word only names the kit.
    lda PL_I
    inc a
    cmp NWORDS
    bcs @pending
    LDWORD
    cmp #$80
    bcs @pending
    jmp @next
@pending:
    lda PL_PENDING
    bne :+
    jmp @next
:   cmp #R_BY
    bne @group
    lda PL_CODE
    and #8
    beq @group
    lda PL_GROUP
    sta PL_K
@near:
    lda PL_K
    cmp NITEMS
    bcs @group
    lda NPSRELS
    asl a
    tax
    sep #$20
    .a8
    lda PL_K
    sta a:PSRELS,x
    lda #R_NEARWATER
    sta a:PSRELS+1,x
    rep #$20
    .a16
    inc NPSRELS
    inc PL_K
    bra @near
@group:
    lda NITEMS
    sta PL_GROUP
    stz PL_PENDING
    jmp @next
@key:
    lda PL_HOME
    cmp #$ff
    bne :+
    ldx PL_CODE
    lda f:home_kit,x
    and #$00ff
    sta PL_HOME
:   lda NITEMS
    cmp #8
    bcs @next
    asl a
    tax
    sep #$20
    .a8
    lda PL_CODE
    sta a:ITEMS,x
    lda PL_COUNT
    sta a:ITEMS+1,x
    rep #$20
    .a16
    lda #1
    sta PL_COUNT
    lda PL_PENDING
    beq @added
    lda PL_GROUP
    sta PL_K
@link:
    lda PL_K
    cmp NITEMS
    bcs @linked
    lda NPRELS
    asl a
    asl a
    tax
    sep #$20
    .a8
    lda PL_K
    sta a:PRELS,x
    lda PL_PENDING
    sta a:PRELS+1,x
    lda NITEMS
    sta a:PRELS+2,x
    rep #$20
    .a16
    inc NPRELS
    inc PL_K
    bra @link
@linked:
    lda NITEMS
    inc a
    sta PL_GROUP
    stz PL_PENDING
@added:
    inc NITEMS
@next:
    inc PL_I
    jmp @loop
@post:
    lda KIT
    cmp #$ff
    bne @gallery
    lda PL_HOME
    cmp #$ff
    bne :+
    lda #0
:   sta KIT
@gallery:
    ldx #0
@scan:
    cpx NITEMS
    bcs @time
    txa
    asl a
    tay
    lda a:ITEMS,y
    and #$00ff
    cmp #K_BELL
    bcc :+
    cmp #K_CASE+1
    bcs :+
    lda #1
    sta GALLERY
:   inx
    bra @scan
@time:
    lda TIME
    cmp #$ff
    bne @moon
    stz TIME
    lda KIT
    cmp #KIT_INTERIOR
    bne @moon
    lda GALLERY
    bne @moon
    lda #1
    sta TIME
@moon:
    ldx #0
@mscan:
    cpx NITEMS
    bcs @done
    txa
    asl a
    tay
    lda a:ITEMS,y
    and #$00ff
    cmp #K_MOON
    bne :+
    lda #2
    sta TIME
:   inx
    bra @mscan
@done:
    rts
.endproc

; ---------------------------------------------------------------- kit
; Copy the thirteen kit pointers for KIT into the direct page.
.proc load_kit
    .a16
    .i16
    lda KIT
    asl a
    asl a
    asl a
    asl a
    sta T0
    asl a
    clc
    adc T0                     ; 48 bytes per kit
    tax
    ldy #0
@loop:
    lda f:kit_dir,x
    sta a:P_DIR,y
    lda f:kit_dir+2,x
    and #$00ff
    sta a:P_DIR+2,y
    inx
    inx
    inx
    iny
    iny
    iny
    iny
    cpy #52
    bne @loop
    lda f:kit_dir,x
    sta T0                     ; BG CHR bytes
    lda f:kit_dir+2,x
    and #$00ff
    sta NBLOCK
    rts
.endproc

; Byte offset of subject A in the SUBJ blob.
.proc subject_off
    .a16
    .i16
    asl a
    inc a
    inc a
    tay
    lda [P_SUBJ],y
    rts
.endproc

; Byte offset of detail A in the SUBJ blob.
.proc detail_off
    .a16
    .i16
    sta T0
    lda [P_SUBJ]
    and #$00ff
    clc
    adc T0
    jmp subject_off
.endproc

; Subject index whose key is A, carry clear when found.
.proc find_subject
    .a16
    .i16
    sta T1
    lda [P_SUBJ]
    and #$00ff
    sta T2
    ldx #0
@loop:
    cpx T2
    bcs @none
    phx
    txa
    jsr subject_off
    tay
    lda [P_SUBJ],y
    and #$00ff
    plx
    cmp T1
    beq @found
    inx
    bra @loop
@found:
    txa
    clc
    rts
@none:
    sec
    rts
.endproc

; New object from subject A, variant X, alternate palette Y (0 or 1).
; Returns its index in A.
.proc make_obj
    .a16
    .i16
    sta T3                     ; subject
    stx T4                     ; variant
    sty T5                     ; alternate
    jsr subject_off
    sta T6                     ; record offset
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    tax                        ; slot
    lda T4
    asl a
    clc
    adc T6
    adc #8
    tay
    lda [P_SUBJ],y
    sta a:OBJS+O_VOFF,x
    sta T7
    stz a:OBJS+O_X,x
    stz a:OBJS+O_Y,x
    ldy T7
    lda [P_SUBJ],y             ; w, h
    sta a:OBJS+O_W,x
    sep #$20
    .a8
    ldy T6
    lda [P_SUBJ],y
    sta a:OBJS+O_KEY,x
    lda T3
    sta a:OBJS+O_SUBJ,x
    lda T4
    sta a:OBJS+O_VAR,x
    iny
    lda [P_SUBJ],y
    sta a:OBJS+O_GROUND,x
    iny
    lda [P_SUBJ],y
    sta a:OBJS+O_EMBED,x
    iny
    lda [P_SUBJ],y
    sta a:OBJS+O_DEPTH,x
    iny
    lda [P_SUBJ],y             ; flags
    pha
    and #$0b
    sta a:OBJS+O_FLAGS,x
    iny
    pla
    and #4
    beq @main
    lda T5
    beq @main
    iny                        ; alternate palette
@main:
    lda [P_SUBJ],y
    sta a:OBJS+O_PAL,x
    lda NOBJ
    inc NOBJ
    rep #$20
    .a16
    and #$00ff
    rts
.endproc

; Prop with key A at x X, variant Y. Carry clear and index in A on success.
.proc add_prop
    .a16
    .i16
    stx PL_K
    sty PL_N
    jsr find_subject
    bcs @none
    pha
    lda NOBJ
    and #$00ff
    cmp #8
    pla
    bcs @none
    ldx PL_N
    ldy #0
    jsr make_obj
    pha
    asl a
    asl a
    asl a
    asl a
    tax
    lda PL_K
    sta a:OBJS+O_X,x
    sep #$20
    .a8
    lda a:OBJS+O_FLAGS,x
    ora #F_PROP
    sta a:OBJS+O_FLAGS,x
    rep #$20
    .a16
    pla
    clc
    rts
@none:
    sec
    rts
.endproc

.proc build_objects
    .a16
    .i16
    stz PL_I
@items:
    lda PL_I
    cmp NITEMS
    bcc :+
    jmp @rels
:   tax
    sep #$20
    .a8
    lda #$ff
    sta a:ITEM_OBJ,x
    rep #$20
    .a16
    txa
    asl a
    tax
    lda a:ITEMS+1,x
    and #$00ff
    sta PL_N                   ; count
    lda a:ITEMS,x
    and #$00ff
    jsr find_subject
    bcc :+
    jmp @nextitem
:   sta PL_SI
    jsr subject_off
    clc
    adc #7
    tay
    lda [P_SUBJ],y
    and #$00ff
    sta PL_K                   ; variants
    stz PL_C
@copies:
    lda PL_C
    cmp PL_N
    bcs @nextitem
    lda NOBJ
    and #$00ff
    cmp #8
    bcs @nextitem
    ldx #0
    ldy #0
    lda PL_C
    beq @make
    ldy #1
    lda PL_K
    cmp #2
    bcc @make
    ldx #1
@make:
    lda PL_C
    bne @later
    lda NOBJ
    ldx PL_I
    sep #$20
    .a8
    sta a:ITEM_OBJ,x
    rep #$20
    .a16
    ldx #0
    ldy #0
@later:
    lda PL_SI
    jsr make_obj
    inc PL_C
    bra @copies
@nextitem:
    inc PL_I
    jmp @items
@rels:
    stz NRELS
    stz NSRELS
    ldx #0
@prel:
    cpx NPRELS
    bcs @psrel
    phx
    txa
    asl a
    asl a
    tax
    lda a:PRELS,x
    and #$00ff
    tay
    lda a:ITEM_OBJ,y
    and #$00ff
    cmp #$ff
    beq @skiprel
    sta PL_K
    lda a:PRELS+2,x
    and #$00ff
    tay
    lda a:ITEM_OBJ,y
    and #$00ff
    cmp #$ff
    beq @skiprel
    sta PL_N
    lda a:PRELS+1,x
    and #$00ff
    tay
    lda PL_K
    ldx PL_N
    jsr push_rel
@skiprel:
    plx
    inx
    bra @prel
@psrel:
    ldx #0
@ps:
    cpx NPSRELS
    bcs @primary
    txa
    asl a
    tay
    lda a:PSRELS,y
    and #$00ff
    phx
    tax
    lda a:ITEM_OBJ,x
    plx
    and #$00ff
    cmp #$ff
    beq @psnext
    pha
    lda NSRELS
    asl a
    tay
    pla
    sep #$20
    .a8
    sta a:SRELS,y
    phx
    txa
    asl a
    tax
    lda a:PSRELS+1,x
    plx
    sta a:SRELS+1,y
    rep #$20
    .a16
    inc NSRELS
@psnext:
    inx
    bra @ps
@primary:
    stz PRIMARY
    ldx #0
@pscan:
    cpx NITEMS
    bcs @land
    lda a:ITEM_OBJ,x
    and #$00ff
    cmp #$ff
    bne @pfound
    inx
    bra @pscan
@pfound:
    sta PRIMARY
@land:
    stz LAND
    lda KIT
    cmp #KIT_COAST
    bne @done
    lda #K_LIGHTHOUSE
    jsr has_key
    bcc @island
    lda #K_PINE
    jsr has_key
    bcs @done
@island:
    lda #1
    sta LAND
@done:
    rts
.endproc

; Append relation (A, Y, X).
.proc push_rel
    .a16
    .i16
    pha
    lda NRELS
    asl a
    asl a
    phx
    tax
    pla                        ; b
    sep #$20
    .a8
    sta a:RELS+2,x
    tya
    sta a:RELS+1,x
    pla
    sta a:RELS,x
    stz a:RELS+3,x
    pla
    rep #$20
    .a16
    inc NRELS
    rts
.endproc

; Carry clear when some object has key A.
.proc has_key
    .a16
    .i16
    sta T0
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta T1
    ldx #0
@loop:
    cpx T1
    bcs @none
    lda a:OBJS+O_KEY,x
    and #$00ff
    cmp T0
    beq @found
    txa
    clc
    adc #16
    tax
    bra @loop
@found:
    clc
    rts
@none:
    sec
    rts
.endproc

; Carry clear when object A is the source of any relation.
.proc rel_source
    .a16
    .i16
    sta T0
    ldx #0
    lda NRELS
    asl a
    asl a
    sta T1
@loop:
    cpx T1
    bcs @none
    lda a:RELS,x
    and #$00ff
    cmp T0
    beq @found
    inx
    inx
    inx
    inx
    bra @loop
@found:
    clc
    rts
@none:
    sec
    rts
.endproc

; Gather objects whose key lies in [T2, T3] and that are not relation
; sources into PL_SMALL.
.proc gather_small
    .a16
    .i16
    stz PL_NSMALL
    stz PL_I
@loop:
    lda NOBJ
    and #$00ff
    cmp PL_I
    beq @done
    bcc @done
    lda PL_I
    asl a
    asl a
    asl a
    asl a
    tax
    lda a:OBJS+O_KEY,x
    and #$00ff
    cmp T2
    bcc @next
    cmp T3
    beq :+
    bcs @next
:   lda T2
    pha
    lda T3
    pha
    lda PL_I
    jsr rel_source
    pla
    sta T3
    pla
    sta T2
    bcc @next
    ldx PL_NSMALL
    lda PL_I
    sep #$20
    .a8
    sta a:PL_SMALL,x
    rep #$20
    .a16
    inc PL_NSMALL
@next:
    inc PL_I
    bra @loop
@done:
    rts
.endproc

; Link every gathered object to the new prop in A with relation Y.
.proc link_small
    .a16
    .i16
    sta PL_K
    sty PL_N
    ldx #0
@loop:
    cpx PL_NSMALL
    bcs @done
    phx
    lda a:PL_SMALL,x
    and #$00ff
    ldx PL_K
    ldy PL_N
    jsr push_rel
    plx
    inx
    bra @loop
@done:
    rts
.endproc

.proc dress
    .a16
    .i16
    lda KIT
    cmp #KIT_INTERIOR
    beq @interior
    cmp #KIT_POND
    beq :+
    jmp @tc
:   lda #K_WILLOW
    ldx #200
    ldy #0
    jsr add_prop
    jmp @tc
@interior:
    lda GALLERY
    bne @gallery
    lda #K_WINDOW
    ldx #8
    ldy #0
    jsr add_prop
    bcs :+
    jsr set_y16
:   lda #K_BOARD
    ldx #72
    ldy #0
    jsr add_prop
    bcs :+
    jsr set_y16
:   lda #K_KETTLE
    sta T2
    lda #K_LAMP
    sta T3
    jsr gather_small
    lda PL_NSMALL
    beq @tc
    lda #K_TABLE
    jsr has_key
    bcc @tc
    lda #K_TABLE
    ldx #64
    ldy #1
    jsr add_prop
    bcs @tc
    ldy #R_ON
    jsr link_small
    bra @tc
@gallery:
    lda #K_BELL
    sta T2
    lda #K_KEY
    sta T3
    jsr gather_small
    lda PL_NSMALL
    beq @tc
    lda #K_CASE
    jsr has_key
    bcc @tc
    lda #K_CASE
    ldx #92
    ldy #0
    jsr add_prop
    bcs @tc
    ldy #R_IN
    jsr link_small
@tc:
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta T0
    ldx #0
@loop:
    cpx T0
    bcs @done
    sep #$20
    .a8
    lda a:OBJS+O_FLAGS,x
    bit #F_TC
    beq :+
    ora #F_PROP
    sta a:OBJS+O_FLAGS,x
:   rep #$20
    .a16
    txa
    clc
    adc #16
    tax
    bra @loop
@done:
    rts
.endproc

.proc set_y16
    .a16
    .i16
    asl a
    asl a
    asl a
    asl a
    tax
    lda #16
    sta a:OBJS+O_Y,x
    rts
.endproc
