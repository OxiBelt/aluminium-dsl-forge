use super::*;

// Six precedence continuations plus primary/postfix/sequence continuations per
// logical nesting level. This also bounds storage for malformed inputs.
const MAX_FRAMES: usize = (MAX_PARSE_RECURSION_DEPTH + 1) * 12;

enum Frame {
  Expression(u8),
  BinaryTail(u8),
  BinaryRight(u8, ParsedExpression, BinaryOp),
  Unary,
  ApplyUnary(UnaryOp, SourceSpan),
  Primary,
  Postfix,
  CloseGroup,
  LeaveNested,
  SequenceItem(Sequence),
  SequenceNext(Sequence),
}

struct Sequence {
  kind: SequenceKind,
  items: ParsedSequence,
}

enum SequenceKind {
  Array(SourceSpan),
  Function(String, SourceSpan),
  Method(ParsedExpression, String),
}

impl Sequence {
  fn is_array(&self) -> bool {
    matches!(self.kind, SequenceKind::Array(_))
  }

  fn closes(&self, token: &TokenKind) -> bool {
    matches!(
      (self.is_array(), token),
      (true, TokenKind::RBracket) | (false, TokenKind::RParen)
    )
  }
}

impl Parser {
  pub(super) fn parse_iterative(&mut self) -> Result<ParsedExpression, DiagnosticReport> {
    let mut frames = vec![Frame::Expression(0)];
    let mut value = None;
    while let Some(frame) = frames.pop() {
      match frame {
        Frame::Expression(level) => {
          if level == 6 {
            self.push_frame(&mut frames, Frame::Unary)?;
          } else {
            self.push_frame(&mut frames, Frame::BinaryTail(level))?;
            self.push_frame(&mut frames, Frame::Expression(level + 1))?;
          }
        }
        Frame::BinaryTail(level) => {
          if let Some(op) = binary_operator(level, &self.peek().kind) {
            self.advance();
            let left = self.take_value(&mut value)?;
            self.push_frame(&mut frames, Frame::BinaryRight(level, left, op))?;
            self.push_frame(&mut frames, Frame::Expression(level + 1))?;
          }
        }
        Frame::BinaryRight(level, left, op) => {
          let right = self.take_value(&mut value)?;
          value = Some(self.binary(left, op, right)?);
          self.push_frame(&mut frames, Frame::BinaryTail(level))?;
        }
        Frame::Unary => {
          let op = match self.peek().kind {
            TokenKind::Bang => Some(UnaryOp::Not),
            TokenKind::Minus => Some(UnaryOp::Neg),
            _ => None,
          };
          if let Some(op) = op {
            let span = self.advance().span;
            self.push_frame(&mut frames, Frame::ApplyUnary(op, span))?;
            self.enter_nested(&mut frames, span, Frame::Unary)?;
          } else {
            self.push_frame(&mut frames, Frame::Postfix)?;
            self.push_frame(&mut frames, Frame::Primary)?;
          }
        }
        Frame::ApplyUnary(op, start) => {
          let expr = self.take_value(&mut value)?;
          let span = start.join(expr.span());
          let depth = self.add_depth(2, expr.serialized_depth, span)?;
          value = Some(self.make_expression(
            || ExprKind::Unary {
              op,
              expr: Box::new(expr.ast),
            },
            span,
            depth,
          )?);
        }
        Frame::Primary => self.primary_frame(&mut frames, &mut value)?,
        Frame::Postfix => {
          if self
            .consume_kind(|kind| matches!(kind, TokenKind::Dot))
            .is_some()
          {
            let receiver = self.take_value(&mut value)?;
            let name = self.expect_identifier()?;
            self.push_frame(&mut frames, Frame::Postfix)?;
            if self
              .consume_kind(|kind| matches!(kind, TokenKind::LParen))
              .is_some()
            {
              self.start_sequence(
                &mut frames,
                &mut value,
                SequenceKind::Method(receiver, name),
              )?;
            } else {
              let span = receiver.span().join(self.previous_span());
              let depth = self.add_depth(2, receiver.serialized_depth, span)?;
              value = Some(self.make_expression(
                || ExprKind::Member {
                  receiver: Box::new(receiver.ast),
                  name,
                },
                span,
                depth,
              )?);
            }
          }
        }
        Frame::CloseGroup => {
          self.expect_kind("expected closing parenthesis", |kind| {
            matches!(kind, TokenKind::RParen)
          })?;
        }
        Frame::LeaveNested => self.recursion_depth -= 1,
        Frame::SequenceItem(sequence) => {
          self.check_collection_width(sequence.items.expressions.len(), self.peek().span)?;
          let span = match sequence.kind {
            SequenceKind::Array(start) => start,
            _ => self.peek().span,
          };
          self.push_frame(&mut frames, Frame::SequenceNext(sequence))?;
          self.enter_nested(&mut frames, span, Frame::Expression(0))?;
        }
        Frame::SequenceNext(mut sequence) => {
          sequence.items.push(self.take_value(&mut value)?);
          if sequence.closes(&self.peek().kind) {
            let end = self.advance().span;
            value = Some(self.finish_sequence(sequence, end)?);
          } else {
            let message = if sequence.is_array() {
              "expected comma in array literal"
            } else {
              "expected comma in argument list"
            };
            self.expect_kind(message, |kind| matches!(kind, TokenKind::Comma))?;
            self.push_frame(&mut frames, Frame::SequenceItem(sequence))?;
          }
        }
      }
    }
    self.take_value(&mut value)
  }

  fn push_frame(&self, frames: &mut Vec<Frame>, frame: Frame) -> Result<(), DiagnosticReport> {
    if frames.len() >= MAX_FRAMES {
      return Err(self.error_here(PARSE_RECURSION_DEPTH_EXCEEDED));
    }
    frames.push(frame);
    Ok(())
  }

  fn take_value(
    &self,
    value: &mut Option<ParsedExpression>,
  ) -> Result<ParsedExpression, DiagnosticReport> {
    value
      .take()
      .ok_or_else(|| self.error_here("expected expression"))
  }

  fn enter_nested(
    &mut self,
    frames: &mut Vec<Frame>,
    span: SourceSpan,
    next: Frame,
  ) -> Result<(), DiagnosticReport> {
    if self.recursion_depth >= MAX_PARSE_RECURSION_DEPTH {
      return Err(DiagnosticReport::single(
        PARSE_RECURSION_DEPTH_EXCEEDED,
        span,
      ));
    }
    self.recursion_depth += 1;
    self.push_frame(frames, Frame::LeaveNested)?;
    self.push_frame(frames, next)
  }

  fn primary_frame(
    &mut self,
    frames: &mut Vec<Frame>,
    value: &mut Option<ParsedExpression>,
  ) -> Result<(), DiagnosticReport> {
    let token = self.advance().clone();
    let expression = match token.kind {
      TokenKind::True => self.make_leaf(|| ExprKind::Bool { value: true }, token.span)?,
      TokenKind::False => self.make_leaf(|| ExprKind::Bool { value: false }, token.span)?,
      TokenKind::Null => self.make_leaf(|| ExprKind::Null, token.span)?,
      TokenKind::Int(value) => self.make_leaf(|| ExprKind::Int { value }, token.span)?,
      TokenKind::Float(value) => self.make_leaf(|| ExprKind::Float { value }, token.span)?,
      TokenKind::String(value) => self.make_leaf(|| ExprKind::String { value }, token.span)?,
      TokenKind::Identifier(name) => {
        validate_identifier(&name, token.span)?;
        if self
          .consume_kind(|kind| matches!(kind, TokenKind::LParen))
          .is_some()
        {
          return self.start_sequence(frames, value, SequenceKind::Function(name, token.span));
        }
        self.make_leaf(|| ExprKind::Identifier { name }, token.span)?
      }
      TokenKind::LParen => {
        self.push_frame(frames, Frame::CloseGroup)?;
        return self.enter_nested(frames, token.span, Frame::Expression(0));
      }
      TokenKind::LBracket => {
        return self.start_sequence(frames, value, SequenceKind::Array(token.span));
      }
      _ => return Err(DiagnosticReport::single("expected expression", token.span)),
    };
    *value = Some(expression);
    Ok(())
  }

  fn start_sequence(
    &mut self,
    frames: &mut Vec<Frame>,
    value: &mut Option<ParsedExpression>,
    kind: SequenceKind,
  ) -> Result<(), DiagnosticReport> {
    let sequence = Sequence {
      kind,
      items: ParsedSequence::default(),
    };
    if sequence.closes(&self.peek().kind) {
      let end = self.advance().span;
      *value = Some(self.finish_sequence(sequence, end)?);
      Ok(())
    } else {
      self.push_frame(frames, Frame::SequenceItem(sequence))
    }
  }

  fn finish_sequence(
    &mut self,
    sequence: Sequence,
    end: SourceSpan,
  ) -> Result<ParsedExpression, DiagnosticReport> {
    let items = sequence.items;
    match sequence.kind {
      SequenceKind::Array(start) => {
        let depth = self.add_depth(3, items.max_serialized_depth, start)?;
        self.make_expression(
          || ExprKind::Array {
            items: items.expressions,
          },
          start.join(end),
          depth,
        )
      }
      SequenceKind::Function(name, start) => {
        let depth = self.add_depth(3, items.max_serialized_depth, start)?;
        self.make_expression(
          || ExprKind::FunctionCall {
            name,
            args: items.expressions,
          },
          start.join(end),
          depth,
        )
      }
      SequenceKind::Method(receiver, name) => {
        let span = receiver.span().join(end);
        let depth = self
          .add_depth(2, receiver.serialized_depth, span)?
          .max(self.add_depth(3, items.max_serialized_depth, span)?);
        self.make_expression(
          || ExprKind::MethodCall {
            receiver: Box::new(receiver.ast),
            name,
            args: items.expressions,
          },
          span,
          depth,
        )
      }
    }
  }
}

fn binary_operator(level: u8, kind: &TokenKind) -> Option<BinaryOp> {
  match (level, kind) {
    (0, TokenKind::OrOr) => Some(BinaryOp::Or),
    (1, TokenKind::AndAnd) => Some(BinaryOp::And),
    (2, TokenKind::EqEq) => Some(BinaryOp::Eq),
    (2, TokenKind::Ne) => Some(BinaryOp::Ne),
    (3, TokenKind::Lt) => Some(BinaryOp::Lt),
    (3, TokenKind::Le) => Some(BinaryOp::Le),
    (3, TokenKind::Gt) => Some(BinaryOp::Gt),
    (3, TokenKind::Ge) => Some(BinaryOp::Ge),
    (4, TokenKind::Plus) => Some(BinaryOp::Add),
    (4, TokenKind::Minus) => Some(BinaryOp::Sub),
    (5, TokenKind::Star) => Some(BinaryOp::Mul),
    (5, TokenKind::Slash) => Some(BinaryOp::Div),
    (5, TokenKind::Percent) => Some(BinaryOp::Rem),
    _ => None,
  }
}
